use crate::model::Kline;
use crate::{CoreError, CoreResult};
use core::fmt::Display;
use core::time::Duration;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

/// Maximum number of klines accepted in a single BingX request.
pub const MAX_LIMIT: u32 = 1440;
/// Default HTTP request timeout in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
/// BingX perpetual-futures klines endpoint.
pub const BINGX_API_KLINES: &str = "https://open-api.bingx.com/openApi/swap/v3/quote/klines";
const RETRY_DELAYS_MS: &[u64] = &[750, 1_500, 3_000];
const BINGX_RETRY_RATE_LIMIT_CODE: i64 = 100_410;

/// Client for BingX perpetual-futures market data.
#[derive(Clone)]
pub struct BingXClient {
    api_key: String,
    secret_key: String,
    anonymous: bool,
    client: reqwest::Client,
}

impl Default for BingXClient {
    fn default() -> Self {
        Self::with_timeout(DEFAULT_TIMEOUT_SECS)
    }
}

impl BingXClient {
    /// Creates an authenticated client with BingX API credentials.
    pub fn new(api_key: &str, secret_key: &str) -> Self {
        Self {
            api_key: api_key.to_string(),
            secret_key: secret_key.to_string(),
            anonymous: false,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
                .build()
                .expect("reqwest client build"),
        }
    }

    /// Creates an anonymous public-endpoint client with a custom timeout.
    pub fn with_timeout(timeout_secs: u64) -> Self {
        Self {
            api_key: String::new(),
            secret_key: String::new(),
            anonymous: true,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(timeout_secs))
                .build()
                .expect("reqwest client build"),
        }
    }

    fn sign_params(&self, params: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(self.secret_key.as_bytes())
            .expect("HMAC accepts any key length");
        mac.update(params.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    fn build_query_params(
        &self,
        symbol: &str,
        interval: &str,
        limit: u32,
        timestamp_ms: u128,
    ) -> Vec<(&'static str, String)> {
        let mut params = vec![
            ("interval", interval.to_string()),
            ("limit", limit.to_string()),
            ("symbol", symbol.to_string()),
            ("time", timestamp_ms.to_string()),
        ];
        params.sort_by_key(|(k, _)| *k);
        if !self.anonymous {
            let query_string = params
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("&");
            let signature = self.sign_params(&query_string);
            params.push(("signature", signature));
        }
        params
    }

    /// Fetches perpetual-futures klines in oldest-first chronological order.
    pub async fn get_futures_klines(
        &self,
        symbol: &str,
        interval: &impl Display,
        limit: u32,
    ) -> CoreResult<Vec<Kline>> {
        let interval_str = interval.to_string();
        for attempt in 0..=RETRY_DELAYS_MS.len() {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| CoreError::Exchange(format!("system clock error: {e}")))?
                .as_millis();
            let params = self.build_query_params(symbol, &interval_str, limit, now_ms);
            let url = reqwest::Url::parse_with_params(BINGX_API_KLINES, params)
                .map_err(|e| CoreError::Exchange(format!("invalid BingX URL: {e}")))?;

            let mut req = self.client.get(url);
            if !self.anonymous {
                req = req.header("X-BX-APIKEY", &self.api_key);
            }

            let response = req.send().await.map_err(|e| {
                CoreError::Exchange(format!("BingX HTTP error: {}", e.without_url()))
            })?;

            if is_retryable_status(response.status())
                && let Some(&delay_ms) = RETRY_DELAYS_MS.get(attempt)
            {
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                continue;
            }

            let response = response.error_for_status().map_err(|e| {
                CoreError::Exchange(format!("BingX status error: {}", e.without_url()))
            })?;

            let payload: serde_json::Value = response
                .json()
                .await
                .map_err(|e| CoreError::Exchange(format!("BingX JSON error: {e}")))?;

            if payload["code"] != 0 {
                if is_retryable_bingx_code(&payload["code"])
                    && let Some(&delay_ms) = RETRY_DELAYS_MS.get(attempt)
                {
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    continue;
                }
                let msg = payload["msg"].as_str().unwrap_or("unknown BingX error");
                return Err(CoreError::Exchange(format!(
                    "BingX API error code {}: {msg}",
                    payload["code"]
                )));
            }

            return deserialize_futures_klines(payload["data"].clone())
                .map_err(|e| CoreError::Exchange(format!("BingX kline decode error: {e}")));
        }

        unreachable!("retry loop always returns on final attempt")
    }
}

fn is_retryable_status(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::TOO_MANY_REQUESTS
            | reqwest::StatusCode::BAD_GATEWAY
            | reqwest::StatusCode::SERVICE_UNAVAILABLE
            | reqwest::StatusCode::GATEWAY_TIMEOUT
    )
}

fn is_retryable_bingx_code(code: &serde_json::Value) -> bool {
    code.as_i64() == Some(BINGX_RETRY_RATE_LIMIT_CODE)
}

/// Deserializes BingX newest-first payload into oldest-first chronological klines.
pub(crate) fn deserialize_futures_klines(
    payload: serde_json::Value,
) -> Result<Vec<Kline>, serde_json::Error> {
    let mut klines: Vec<Kline> = serde_json::from_value(payload)?;
    klines.reverse();
    Ok(klines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signs_only_authenticated_requests() {
        let anon = BingXClient::default();
        let anon_params = anon.build_query_params("BTC-USDT", "4h", 10, 1_700_000_000_000);
        assert!(anon_params.iter().all(|(k, _)| *k != "signature"));

        let authed = BingXClient::new("k", "s");
        let authed_params = authed.build_query_params("BTC-USDT", "4h", 10, 1_700_000_000_000);
        assert!(authed_params.iter().any(|(k, _)| *k == "signature"));
    }

    #[test]
    fn reverses_newest_first_bingx_payload() {
        let payload = json!([
            {"open":"102","high":"103","low":"101","close":"102.5","volume":"12","time":2000},
            {"open":"100","high":"101","low":"99","close":"100.5","volume":"10","time":1000}
        ]);
        let klines = deserialize_futures_klines(payload).unwrap();
        assert_eq!(klines.len(), 2);
        assert_eq!(klines[0].time, 1000);
        assert_eq!(klines[1].time, 2000);
    }

    #[test]
    fn recognizes_retryable_bingx_statuses_and_codes() {
        assert!(is_retryable_status(reqwest::StatusCode::TOO_MANY_REQUESTS));
        assert!(is_retryable_status(
            reqwest::StatusCode::SERVICE_UNAVAILABLE
        ));
        assert!(!is_retryable_status(reqwest::StatusCode::BAD_REQUEST));
        assert!(!is_retryable_status(reqwest::StatusCode::OK));

        assert!(is_retryable_bingx_code(&json!(100_410)));
        assert!(!is_retryable_bingx_code(&json!(100_400)));
        assert!(!is_retryable_bingx_code(&json!(0)));
    }
}
