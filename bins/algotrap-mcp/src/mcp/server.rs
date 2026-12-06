//! Single native data-tool registration exposing 4 grouped market tools.

use algotrap_core::exchange::bingx::BingXClient;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::CallToolResult,
    service::RequestContext,
    tool, tool_handler, tool_router,
};

use crate::capabilities::{
    indicators::{self, GapZonesArguments, IndicatorsArguments},
    market::{
        bingx::{self, BarsArguments},
        candles::CandleRequests,
        profiles::TickerProfiles,
    },
};

/// Stateless market-data MCP server sharing a process-local BingX snapshot cache.
pub struct DataServer {
    pub(crate) candles: CandleRequests,
    pub(crate) profiles: TickerProfiles,
    tool_router: ToolRouter<Self>,
}

impl DataServer {
    pub fn new(client: BingXClient, profiles: TickerProfiles) -> Self {
        Self {
            candles: CandleRequests::new(client),
            profiles,
            tool_router: Self::tool_router() + Self::iching_router(),
        }
    }
}

#[tool_router]
impl DataServer {
    #[tool(
        name = "bingx_futures_bars",
        description = "Read BingX perpetual-futures OHLCV bars. Symbol alone returns one closed 4h candle. Choose timeframe and last_rows independently of limit (fetch depth). Set parent={timeframe,open_utc} to read child slots of that UTC interval. include_forming opts in."
    )]
    async fn bingx_futures_bars(
        &self,
        arguments: Parameters<BarsArguments>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        bingx::bingx_futures_bars(&self.candles, arguments, ctx).await
    }

    #[tool(
        name = "bingx_futures_indicators",
        description = "Compute selected BingX futures TA indicators over full fetch history (independent of last_rows). Pass indicators=[...] to select a subset of the 20 supported indicators (defaults to core set: ema200, atr, atr_percent, rssi, structure_power, volume_sma). Only requested indicators + close + UTC row stamps are returned."
    )]
    async fn bingx_futures_indicators(
        &self,
        arguments: Parameters<IndicatorsArguments>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        indicators::read_indicators(self, arguments.0, ctx).await
    }

    #[tool(
        name = "atr_gap_zones",
        description = "Return prior qualifying ATR gap zones strictly before the last displayed candle's open_utc, ordered oldest-first."
    )]
    async fn atr_gap_zones(
        &self,
        arguments: Parameters<GapZonesArguments>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        indicators::read_gap_zones(self, arguments.0, ctx).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for DataServer {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_registers_exactly_four_grouped_tools() {
        let server = DataServer::new(BingXClient::default(), TickerProfiles::default());
        let mut names: Vec<_> = server
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.into_owned())
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "atr_gap_zones",
                "bingx_futures_bars",
                "bingx_futures_indicators",
                "iching_plum_blossom",
            ]
        );
    }
}
