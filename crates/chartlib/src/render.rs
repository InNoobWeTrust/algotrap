use serde_json::{Map, Value};

use crate::{
    ChartContractError, ChartRegistry, FixedChartDocument, RegistryEntryMeta,
    validate_fixed_document, validate_registry,
};

pub(crate) const INTERACTIVE_TEMPLATE: &str = include_str!("templates/interactive.html");

/// Readiness bridge: flips `data-chart-state="ready"` ONLY when `onIntervalUpdate` completes data binding.
const DOM_READINESS_SCRIPT: &str = r#"<script id="chartlib-readiness">(function(){var body=document.body||document.documentElement;body.setAttribute('data-chart-state','pending');window.__chartlibMarkReady=function(){body.setAttribute('data-chart-state','ready');};window.__chartlibMarkFailed=function(){body.setAttribute('data-chart-state','failed');};window.addEventListener('error',function(){window.__chartlibMarkFailed();},false);window.addEventListener('unhandledrejection',function(){window.__chartlibMarkFailed();});})();</script>"#;

const PICKER_HIDE_CSS: &str = "<style id=\"chartlib-picker-hide\">#overlay>wa-divider,#ticker-row,#ticker-select,#tf-picker,#tf-btns{display:none!important}</style>";

fn escape_script_json(raw: String) -> String {
    raw.replace('<', "\\u003c")
}

fn inject_readiness(html: String) -> String {
    html.replacen("<body>", &format!("<body>{DOM_READINESS_SCRIPT}"), 1)
}

/// Renders the interactive multi-ticker HTML shell.
pub fn render_interactive_html(registry: &ChartRegistry) -> Result<String, ChartContractError> {
    validate_registry(registry)?;
    let html = render_template(&registry.tickers, &registry.chart_tfs)?;
    Ok(inject_readiness(html))
}

/// Renders a standalone fixed chart document with embedded JSON and picker controls hidden.
pub fn render_fixed_html(document: &FixedChartDocument) -> Result<String, ChartContractError> {
    validate_fixed_document(document)?;
    let dataset = &document.dataset;
    let ticker = RegistryEntryMeta {
        symbol: dataset.key.ticker.clone(),
        sl_percent: document.sl_percent.clone(),
        tol_percent: document.tol_percent.clone(),
        default_tf: dataset.key.timeframe.clone(),
    };
    let tickers = serde_json::to_value([ticker]).map_err(ChartContractError::json)?;
    let chart_tfs =
        serde_json::to_value([dataset.key.timeframe.clone()]).map_err(ChartContractError::json)?;
    let mut html = render_template(&tickers, &chart_tfs)?;
    html = html.replacen("</head>", &format!("{PICKER_HIDE_CSS}</head>"), 1);

    let mut timeframes = Map::new();
    timeframes.insert(
        dataset.key.timeframe.clone(),
        serde_json::json!({
            "candles": dataset.records,
            "gapZones": dataset.gap_zones,
        }),
    );
    let payload = escape_script_json(
        serde_json::to_string(&Value::Object(timeframes)).map_err(ChartContractError::json)?,
    );
    let path = escape_script_json(
        serde_json::to_string(&format!("data/{}.json", dataset.key.ticker))
            .map_err(ChartContractError::json)?,
    );
    let config = escape_script_json(
        serde_json::to_string(&serde_json::json!({
            "title": document.title,
            "subtitle": document.subtitle,
            "displaySymbol": dataset.display_symbol,
        }))
        .map_err(ChartContractError::json)?,
    );
    let shim = format!(
        "<script id=\"chartlib-fixed\">window.__CHARTLIB_CONFIG__={config};window.__CHARTLIB_EMBEDDED__={payload};(function(){{const originalFetch=window.fetch.bind(window);window.fetch=(input,...args)=>String(input).includes({path})?Promise.resolve(new Response(JSON.stringify(window.__CHARTLIB_EMBEDDED__),{{status:200,headers:{{'Content-Type':'application/json'}}}})):originalFetch(input,...args);}})();</script>"
    );
    Ok(inject_readiness(html.replacen(
        "<body>",
        &format!("<body>{shim}"),
        1,
    )))
}

fn render_template(tickers: &Value, chart_tfs: &Value) -> Result<String, ChartContractError> {
    let tickers =
        escape_script_json(serde_json::to_string(tickers).map_err(ChartContractError::json)?);
    let chart_tfs =
        escape_script_json(serde_json::to_string(chart_tfs).map_err(ChartContractError::json)?);
    Ok(INTERACTIVE_TEMPLATE
        .replace("{{ tickers_json }}", &tickers)
        .replace("{{ chart_tfs }}", &chart_tfs)
        .trim()
        .to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ChartRecord, DatasetKey, DocumentKind, FIXED_DOCUMENT_SCHEMA_VERSION, InteractiveDataset,
        REGISTRY_SCHEMA_VERSION,
    };

    fn sample_doc(title: &str) -> FixedChartDocument {
        FixedChartDocument {
            schema_version: FIXED_DOCUMENT_SCHEMA_VERSION,
            kind: DocumentKind::FixedDocument,
            title: title.into(),
            subtitle: Some("4h decision".into()),
            sl_percent: None,
            tol_percent: None,
            dataset: InteractiveDataset {
                key: DatasetKey::new("BTC-USDT", "4h"),
                display_symbol: "BingX:BTC-USDT".into(),
                records: vec![ChartRecord::from_iter([
                    ("time".into(), Value::from(1_704_067_200_000_i64)),
                    ("open".into(), Value::from(100.0)),
                    ("high".into(), Value::from(102.0)),
                    ("low".into(), Value::from(99.0)),
                    ("close".into(), Value::from(101.0)),
                    ("volume".into(), Value::from(1_000.0)),
                ])],
                gap_zones: vec![],
            },
        }
    }

    #[test]
    fn interactive_keeps_picker_and_fixed_hides_picker_and_honors_title() {
        let interactive = render_interactive_html(&ChartRegistry {
            schema_version: REGISTRY_SCHEMA_VERSION,
            tickers: serde_json::json!([{
                "symbol": "BTC-USDT",
                "sl_percent": "2",
                "tol_percent": "1.00",
                "default_tf": "4h"
            }]),
            chart_tfs: serde_json::json!(["4h"]),
        })
        .unwrap();
        assert!(!interactive.contains("chartlib-picker-hide"));
        assert!(interactive.contains("window.__chartlibMarkReady?.()"));

        let fixed =
            render_fixed_html(&sample_doc("Custom </script></Script><script>alert(1)")).unwrap();
        assert!(fixed.contains("chartlib-picker-hide"));
        assert!(fixed.contains("window.__CHARTLIB_CONFIG__"));
        assert!(fixed.contains("fixed-title"));
        assert!(fixed.contains("4h decision"));
        assert!(fixed.contains("\\u003c/Script"));
        assert!(!fixed.contains("</Script"));
        assert!(!fixed.contains("alert(1)</script>"));
        assert!(fixed.contains(
            "addEventListener('error',function(){window.__chartlibMarkFailed();},false)"
        ));
    }
}
