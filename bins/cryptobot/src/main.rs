use core::error::Error;
use core::time::Duration;
use std::collections::BTreeMap;

use algotrap_core::exchange::bingx::{BingXClient, MAX_LIMIT};
use algotrap_core::model::{Timeframe, ValidatedTicker};
use algotrap_core::time_utils::next_close_across_tfs;
use chartlib::{
    ChartRegistry, InteractiveDataset, REGISTRY_SCHEMA_VERSION, RegistryEntryMeta,
    render_interactive_html, validate_interactive_dataset,
};
use dotenv::dotenv;
use futures::future::join_all;
use serde::Deserialize;

mod presentation;

#[derive(Debug, Clone, Deserialize)]
struct TickerConf {
    symbol: String,
    sl_percent: f64,
    tol_percent: f64,
    default_tf: Timeframe,
}

#[derive(Debug, Clone, Deserialize)]
struct EnvConf {
    #[serde(deserialize_with = "deserialize_tickers")]
    tickers: Vec<TickerConf>,
    #[serde(deserialize_with = "deserialize_tfs")]
    chart_tfs: Vec<Timeframe>,
    #[serde(default = "default_scan_interval")]
    scan_interval_secs: u64,
    #[serde(default = "default_timeout_secs")]
    timeout_secs: u64,
}

fn deserialize_tickers<'de, D>(deserializer: D) -> Result<Vec<TickerConf>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    if value.trim().is_empty() {
        return Err(serde::de::Error::custom(
            "TICKERS is required and must not be empty",
        ));
    }
    serde_json::from_str(&value)
        .map_err(|e| serde::de::Error::custom(format!("failed to parse TICKERS as JSON: {e}")))
}

fn deserialize_tfs<'de, D>(deserializer: D) -> Result<Vec<Timeframe>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    if value.trim().is_empty() {
        return Err(serde::de::Error::custom(
            "CHART_TFS is required and must not be empty",
        ));
    }
    value
        .split(',')
        .map(|tf| tf.trim().parse().map_err(serde::de::Error::custom))
        .collect()
}

fn require_non_empty_env(name: &str) -> Result<(), Box<dyn Error + Send + Sync>> {
    match std::env::var(name) {
        Ok(v) if !v.trim().is_empty() => Ok(()),
        Ok(_) => Err(format!("{name} is required but is empty").into()),
        Err(std::env::VarError::NotPresent) => {
            Err(format!("{name} is required but was not set").into())
        }
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(format!("{name} must be valid Unicode").into())
        }
    }
}

fn default_scan_interval() -> u64 {
    900
}

fn default_timeout_secs() -> u64 {
    10
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    dotenv().ok();
    require_non_empty_env("TICKERS")?;
    require_non_empty_env("CHART_TFS")?;
    let conf: EnvConf = envy::from_env()?;
    let loop_mode = std::env::args().any(|arg| arg == "--loop");

    if !loop_mode {
        return run_cycle(&conf).await;
    }

    loop {
        if let Err(error) = run_cycle(&conf).await {
            eprintln!("Cryptobot scan cycle failed: {error:#}");
        }
        let maximum = Duration::from_secs(conf.scan_interval_secs);
        let delay = next_close_across_tfs(&conf.chart_tfs, chrono::Utc::now())
            .map(|(seconds, _)| Duration::from_secs(seconds.saturating_sub(5).max(10)))
            .unwrap_or(maximum)
            .min(maximum);
        tokio::time::sleep(delay).await;
    }
}

struct InteractivePublication {
    registry: ChartRegistry,
    datasets: BTreeMap<String, serde_json::Value>,
}

async fn run_cycle(conf: &EnvConf) -> Result<(), Box<dyn Error + Send + Sync>> {
    let client = BingXClient::with_timeout(conf.timeout_secs);
    let timeout = Duration::from_secs(conf.timeout_secs);
    let mut candidates = Vec::new();

    for ticker in &conf.tickers {
        eprintln!("Processing {}...", ticker.symbol);
        match tokio::time::timeout(
            timeout * conf.chart_tfs.len().max(1) as u32,
            process_ticker(ticker, &conf.chart_tfs, &client),
        )
        .await
        {
            Ok(Ok(datasets)) if !datasets.is_empty() => {
                candidates.push((ticker_meta(ticker), datasets));
            }
            Ok(Ok(_)) => eprintln!("  No usable chart data for {}", ticker.symbol),
            Ok(Err(error)) => eprintln!("  Error processing {}: {error:#}", ticker.symbol),
            Err(_) => eprintln!("  Timeout processing {}", ticker.symbol),
        }
    }

    let chart_tfs = conf.chart_tfs.iter().map(ToString::to_string).collect();
    let publication = build_interactive_publication(candidates, chart_tfs)?;
    write_interactive_publication(std::path::Path::new("output"), &publication).await
}

fn ticker_meta(ticker: &TickerConf) -> RegistryEntryMeta {
    RegistryEntryMeta {
        symbol: ticker.symbol.clone(),
        sl_percent: Some(format!("{:.0}", ticker.sl_percent * 100.0)),
        tol_percent: Some(format!("{:.2}", ticker.tol_percent * 100.0)),
        default_tf: ticker.default_tf.to_string(),
    }
}

async fn process_ticker(
    ticker: &TickerConf,
    chart_tfs: &[Timeframe],
    client: &BingXClient,
) -> Result<Vec<InteractiveDataset>, Box<dyn Error + Send + Sync>> {
    let validated = ValidatedTicker::new(&ticker.symbol, ticker.sl_percent, ticker.tol_percent)?;
    let mut ordered = Vec::with_capacity(chart_tfs.len());
    for &tf in chart_tfs {
        if !ordered.contains(&tf) {
            ordered.push(tf);
        }
    }

    let fetched = join_all(ordered.iter().map(|&tf| {
        let symbol = ticker.symbol.clone();
        async move {
            client
                .get_futures_klines(&symbol, &tf, MAX_LIMIT)
                .await
                .map(|klines| (tf, klines))
        }
    }))
    .await;

    let display_symbol = format!("BingX:{}", ticker.symbol);
    let mut out = Vec::new();
    for result in fetched {
        match result {
            Ok((tf, klines)) => {
                match presentation::build_dataset(&klines, tf, &validated, &display_symbol) {
                    Ok(ds) => out.push(ds),
                    Err(err) => eprintln!("  Error computing {} {tf}: {err}", ticker.symbol),
                }
            }
            Err(err) => eprintln!("  Error fetching {}: {err}", ticker.symbol),
        }
    }
    Ok(out)
}

fn build_interactive_publication(
    candidates: Vec<(RegistryEntryMeta, Vec<InteractiveDataset>)>,
    chart_tfs: Vec<String>,
) -> Result<InteractivePublication, Box<dyn Error + Send + Sync>> {
    let mut tickers = Vec::new();
    let mut datasets = BTreeMap::new();
    for (ticker, datasets_for_ticker) in candidates {
        let mut timeframes = BTreeMap::new();
        for dataset in datasets_for_ticker {
            validate_interactive_dataset(&dataset)?;
            let payload = dataset.to_timeframe_payload()?;
            timeframes.insert(dataset.key.timeframe, payload);
        }
        if !timeframes.is_empty() {
            datasets.insert(ticker.symbol.clone(), serde_json::to_value(timeframes)?);
            tickers.push(ticker);
        }
    }
    if tickers.is_empty() {
        return Err("no valid chart datasets to publish".into());
    }
    Ok(InteractivePublication {
        registry: ChartRegistry {
            schema_version: REGISTRY_SCHEMA_VERSION,
            tickers: serde_json::to_value(tickers)?,
            chart_tfs: serde_json::to_value(chart_tfs)?,
        },
        datasets,
    })
}

async fn write_interactive_publication(
    output_dir: &std::path::Path,
    publication: &InteractivePublication,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let data_dir = output_dir.join("data");
    tokio::fs::create_dir_all(&data_dir).await?;
    for (symbol, dataset) in &publication.datasets {
        let path = data_dir.join(format!("{symbol}.json"));
        tokio::fs::write(&path, serde_json::to_string(dataset)?).await?;
        eprintln!("  Wrote {}", path.display());
    }
    let html = render_interactive_html(&publication.registry)?;
    let index = output_dir.join("index.html");
    tokio::fs::write(&index, html).await?;
    eprintln!("Wrote {}", index.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use algotrap_core::model::Kline;

    #[tokio::test]
    async fn publication_generates_shared_chart_dataset_and_index_html() {
        let validated = ValidatedTicker::new("BTC-USDT", 0.02, 0.01).unwrap();
        let klines: Vec<Kline> = (0..5)
            .map(|i| Kline {
                open: 100.0 + i as f64,
                high: 105.0 + i as f64,
                low: 98.0 + i as f64,
                close: 103.0 + i as f64,
                volume: 1_000.0,
                time: 1_704_067_200_000 + i * 3_600_000,
                adjclose: None,
            })
            .collect();
        let ds = presentation::build_dataset(&klines, Timeframe::H1, &validated, "BingX:BTC-USDT")
            .unwrap();
        assert_eq!(ds.records.len(), 5);

        let publication = build_interactive_publication(
            vec![(
                RegistryEntryMeta {
                    symbol: "BTC-USDT".into(),
                    sl_percent: Some("2".into()),
                    tol_percent: Some("1.00".into()),
                    default_tf: "1h".into(),
                },
                vec![ds],
            )],
            vec!["1h".into()],
        )
        .unwrap();

        let root = std::env::temp_dir().join(format!("cryptobot-pub-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&root).await;
        write_interactive_publication(&root, &publication)
            .await
            .unwrap();
        let html = tokio::fs::read_to_string(root.join("index.html"))
            .await
            .unwrap();
        assert!(html.contains("LightweightCharts.createChart"));
        assert!(!html.contains("chartlib-picker-hide"));

        let json = tokio::fs::read_to_string(root.join("data/BTC-USDT.json"))
            .await
            .unwrap();
        let data: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(data["1h"]["candles"].as_array().unwrap().len(), 5);
        assert!(data["1h"]["gapZones"].is_array());
        let forecast = data["1h"]["forecast"].as_array().unwrap();
        assert_eq!(forecast.len(), 10);
        assert!(forecast[0]["orig_label"].is_string());
        let _ = tokio::fs::remove_dir_all(&root).await;
    }
}
