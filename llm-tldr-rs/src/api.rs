use std::time::Duration;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub message: String,
}

pub async fn get_with_retry(url: &str, attempts: usize, delay_ms: u64) -> Result<HealthResponse> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let mut wait = delay_ms;
    for idx in 0..attempts {
        if let Some(mock) = url.strip_prefix("mock://") {
            match mock {
                "ok" => {
                    return Ok(HealthResponse {
                        ok: true,
                        message: "ok".to_string(),
                    })
                }
                "retriable" if idx + 1 < attempts => {
                    sleep(Duration::from_millis(wait)).await;
                    wait = wait.saturating_mul(2);
                    continue;
                }
                "retriable" => {
                    return Ok(HealthResponse {
                        ok: false,
                        message: "non-success status 503 Service Unavailable".to_string(),
                    })
                }
                _ => {
                    return Ok(HealthResponse {
                        ok: false,
                        message: "non-success status 404 Not Found".to_string(),
                    })
                }
            }
        }

        let response = client.get(url).send().await;
        match response {
            Ok(resp) if resp.status().is_success() => {
                let parsed = resp.json::<HealthResponse>().await?;
                return Ok(parsed);
            }
            Ok(resp) if retriable(resp.status()) && idx + 1 < attempts => {
                sleep(Duration::from_millis(wait)).await;
                wait = wait.saturating_mul(2);
            }
            Ok(resp) => {
                let parsed = HealthResponse {
                    ok: false,
                    message: format!("non-success status {}", resp.status()),
                };
                return Ok(parsed);
            }
            Err(err) if idx + 1 < attempts => {
                let _ = err;
                sleep(Duration::from_millis(wait)).await;
                wait = wait.saturating_mul(2);
            }
            Err(err) => return Err(err.into()),
        }
    }

    Ok(HealthResponse {
        ok: false,
        message: "retry budget exhausted".to_string(),
    })
}

fn retriable(code: StatusCode) -> bool {
    code.is_server_error() || code == StatusCode::TOO_MANY_REQUESTS
}
