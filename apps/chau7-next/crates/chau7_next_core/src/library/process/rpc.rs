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
        // The child's public read-only mode and supported methods are fixed
        // at startup. A pinned call still checks its revision at the server
        // and in decode. New searches must discover the current revision.
        let revision = match &self.negotiated {
            Some((methods, pin))
                if methods.contains(&query.operation) && query.revision.as_ref() == Some(pin) =>
            {
                pin.clone()
            }
            _ => {
                let caps = self.tool(
                    json!({"schema_version":1,"operation":"capabilities","collection":"public"}),
                    cancel,
                    deadline,
                )?;
                let revision = wire::negotiate(&caps, &query)?;
                // Keep only known method names from this read-only child. Never cache
                // results, authority, user input or arbitrary server-provided strings.
                let offered = caps["result"]["input_schema"]["properties"]["operation"]["enum"]
                    .as_array()
                    .ok_or(Failure::Incompatible)?;
                let methods = READ_METHODS
                    .iter()
                    .copied()
                    .filter(|method| offered.iter().any(|op| op.as_str() == Some(*method)))
                    .collect();
                self.negotiated = Some((methods, revision.clone()));
                revision
            }
        };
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
        serde_json::to_writer(&mut request, &frame).map_err(|_| Failure::Incompatible)?;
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
