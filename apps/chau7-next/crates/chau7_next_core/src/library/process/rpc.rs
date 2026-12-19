use super::*;
const PROTOCOL: &str = "2025-06-18";

impl Session {
    pub(super) fn page(
        &mut self,
        query: Query,
        cancel: &Cancellation,
        deadline: Instant,
    ) -> Result<Page, Failure> {
        self.bytes = 0;
        if self.sequence == 0 {
            let init = self.rpc(
                "initialize",
                json!({
                    "protocolVersion": PROTOCOL,
                    "capabilities": {},
                    "clientInfo": {"name": "chau7-help", "version": "1"}
                }),
                cancel,
                deadline,
            )?;
            if init["protocolVersion"] != PROTOCOL
                || init["serverInfo"]["name"] != "aethyme-knowledge"
                || !init["capabilities"]["tools"].is_object()
            {
                return Err(Failure::Incompatible);
            }
        }
        let caps = self.tool(
            json!({"schema_version":1,"operation":"capabilities","collection":"public"}),
            cancel,
            deadline,
        )?;
        let revision = wire::negotiate(&caps, &query)?;
        let response = self.tool(
            json!({
               "schema_version": 1,
               "operation": query.operation,
               "revision": revision,
               "request": query.text,
               "collection": "public",
               "limit": 6,
               "cursor": query.cursor
            }),
            cancel,
            deadline,
        )?;
        check(cancel, deadline)?;
        let mut page = wire::decode(response, query, revision)?;
        page.response_bytes = self.bytes;
        Ok(page)
    }

    fn tool(
        &mut self,
        arguments: Value,
        cancel: &Cancellation,
        deadline: Instant,
    ) -> Result<Value, Failure> {
        let reply = self.rpc(
            "tools/call",
            json!({"name":"knowledge","arguments":arguments}),
            cancel,
            deadline,
        )?;
        let Some([item]) = reply["content"].as_array().map(Vec::as_slice) else {
            return Err(Failure::Incompatible);
        };
        if item["type"] != "text" {
            return Err(Failure::Incompatible);
        }
        let text = item["text"].as_str().ok_or(Failure::Incompatible)?;
        if text.len() > MAX {
            return Err(Failure::TooLarge);
        }
        let value: Value = serde_json::from_str(text).map_err(|_| Failure::Incompatible)?;
        if reply["isError"].as_bool() != value["ok"].as_bool().map(|ok| !ok) {
            return Err(Failure::Incompatible);
        }
        wire::validate(&value)?;
        Ok(value)
    }

    fn rpc(
        &mut self,
        method: &str,
        params: Value,
        cancel: &Cancellation,
        deadline: Instant,
    ) -> Result<Value, Failure> {
        let mut request = Vec::new();
        if self.sequence == 1 {
            request.extend_from_slice(
                b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            );
        }
        self.sequence = self.sequence.checked_add(1).ok_or(Failure::Unavailable)?;
        let frame = json!({"jsonrpc":"2.0","id":self.sequence,"method":method,"params":params});
        request.extend_from_slice(frame.to_string().as_bytes());
        request.push(b'\n');
        if request.len() > MAX {
            return Err(Failure::TooLarge);
        }
        let bytes = self.exchange(request, cancel, deadline)?;
        let mut reply: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Incompatible)?;
        // A disabled K6 service emits one bare error before it reads stdin.
        if self.sequence == 1
            && reply.get("jsonrpc").is_none()
            && wire::validate(&reply) == Err(Failure::Unavailable)
        {
            return Err(Failure::Unavailable);
        }
        if reply["jsonrpc"] != "2.0"
            || reply["id"] != self.sequence
            || reply.get("error").is_some()
            || !reply["result"].is_object()
        {
            return Err(Failure::Incompatible);
        }
        Ok(reply["result"].take())
    }
}
