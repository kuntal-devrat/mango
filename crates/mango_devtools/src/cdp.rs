use std::collections::HashMap;

use mango_html::dom::{Document, NodeId};
use mango_layout::box_tree::LayoutBox;

/// Parses a simple JSON-RPC 2.0 request: id, method, and string key-value params.
pub(crate) fn parse_json_rpc(input: &str) -> Option<(u64, String, HashMap<String, String>)> {
    let v: serde_json::Value = serde_json::from_str(input).ok()?;
    let id = v.get("id").and_then(|id| id.as_u64()).unwrap_or(0);
    let method = v.get("method").and_then(|m| m.as_str())?.to_string();
    let mut params = HashMap::new();
    if let Some(p_obj) = v.get("params").and_then(|p| p.as_object()) {
        for (k, val) in p_obj {
            let val_str = match val {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            params.insert(k.clone(), val_str);
        }
    }
    Some((id, method, params))
}

/// Chrome DevTools Protocol (CDP) session dispatcher.
#[derive(Debug, Clone, Default)]
pub struct CdpSession {
    pub session_id: String,
    pub enabled_domains: Vec<String>,
}

impl CdpSession {
    pub fn new() -> Self {
        Self {
            session_id: "mango-cdp-session-1".to_string(),
            enabled_domains: Vec::new(),
        }
    }

    /// Dispatches an incoming JSON-RPC 2.0 message and returns the response string.
    pub fn handle_message(
        &mut self,
        json_str: &str,
        doc: Option<&Document>,
        root_box: Option<&LayoutBox>,
    ) -> String {
        let (id, method, params) = match parse_json_rpc(json_str) {
            Some(parsed) => parsed,
            None => {
                return r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#.to_string();
            }
        };

        match method.as_str() {
            // Page Domain
            "Page.enable" => {
                self.enable_domain("Page");
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "Page.navigate" => {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"frameId":"main-frame","loaderId":"mango-loader-1"}}}}"#
                )
            }
            "Page.reload" => {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "Page.captureScreenshot" => {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"data":""}}}}"#)
            }

            // DOM Domain
            "DOM.enable" => {
                self.enable_domain("DOM");
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "DOM.getDocument" => {
                if let Some(d) = doc {
                    let root_id = d.root();
                    let child_count = d.children(root_id).count();
                    format!(
                        r##"{{"jsonrpc":"2.0","id":{id},"result":{{"root":{{"nodeId":{},"backendNodeId":{},"nodeType":9,"nodeName":"#document","childNodeCount":{}}}}}}}"##,
                        root_id.index(),
                        root_id.index(),
                        child_count
                    )
                } else {
                    format!(
                        r##"{{"jsonrpc":"2.0","id":{id},"result":{{"root":{{"nodeId":1,"nodeType":9,"nodeName":"#document"}}}}}}"##
                    )
                }
            }
            "DOM.querySelector" => {
                let target_node_id = params
                    .get("nodeId")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"nodeId":{target_node_id}}}}}"#)
            }
            "DOM.querySelectorAll" => {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"nodeIds":[]}}}}"#)
            }
            "DOM.getBoxModel" => {
                if let Some(target_id_str) = params.get("nodeId")
                    && let Ok(nid_idx) = target_id_str.parse::<usize>()
                    && let Some(root) = root_box
                    && let Some(target_box) =
                        root.find_box_for_node(NodeId::from_raw(nid_idx as u32))
                {
                    let bb = target_box.dimensions.border_box();
                    let x = bb.x();
                    let y = bb.y();
                    let w = bb.width();
                    let h = bb.height();
                    format!(
                        r#"{{"jsonrpc":"2.0","id":{id},"result":{{"model":{{"content":[{x},{y},{x_plus_w},{y},{x_plus_w},{y_plus_h},{x},{y_plus_h}],"width":{w},"height":{h}}}}}}}"#,
                        x_plus_w = x + w,
                        y_plus_h = y + h,
                    )
                } else {
                    format!(
                        r#"{{"jsonrpc":"2.0","id":{id},"result":{{"model":{{"content":[0,0,100,0,100,100,0,100],"width":100,"height":100}}}}}}"#
                    )
                }
            }

            // CSS Domain
            "CSS.enable" => {
                self.enable_domain("CSS");
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "CSS.getComputedStyleForNode" => {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"computedStyle":[{{"name":"display","value":"block"}},{{"name":"box-sizing","value":"content-box"}},{{"name":"position","value":"static"}}]}}}}"#
                )
            }
            "CSS.getMatchedStylesForNode" => {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"matchedCSSRules":[],"inlineStyle":null}}}}"#
                )
            }

            // Runtime Domain
            "Runtime.enable" => {
                self.enable_domain("Runtime");
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "Runtime.evaluate" => {
                let expr = params.get("expression").cloned().unwrap_or_default();
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"result":{{"type":"string","value":{:?}}}}}}}"#,
                    expr
                )
            }
            "Runtime.getProperties" => {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"result":[]}}}}"#)
            }

            // Network Domain
            "Network.enable" => {
                self.enable_domain("Network");
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#)
            }
            "Network.getResponseBody" => {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"body":"","base64Encoded":false}}}}"#
                )
            }

            other => {
                let msg = serde_json::to_string(&format!("Method not found: {other}"))
                    .unwrap_or_else(|_| "\"Method not found\"".to_string());
                format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32601,"message":{msg}}}}}"#)
            }
        }
    }

    fn enable_domain(&mut self, domain: &str) {
        if !self.enabled_domains.iter().any(|d| d == domain) {
            self.enabled_domains.push(domain.to_string());
        }
    }
}
