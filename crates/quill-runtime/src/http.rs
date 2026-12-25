//! Asynchronous HTTP Client & Discord Webhook system for Quill plugins.
//!
//! Offloads all network I/O to background threads with zero tick lag.

use std::time::Duration;

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);

pub fn http_request_async<F>(
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout: Duration,
    on_complete: F,
) where
    F: FnOnce(Result<(u16, String), String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new().timeout(timeout).build();
        let mut request = agent
            .request(&method, &url)
            .set("User-Agent", "Quill-Server/1.0");
        for (key, value) in &headers {
            request = request.set(key, value);
        }
        let response = match body {
            Some(body) => request.send_string(&body),
            None => request.call(),
        };
        match response {
            Ok(response) => {
                let status = response.status();
                let text = response.into_string().unwrap_or_default();
                on_complete(Ok((status, text)));
            }
            Err(e) => on_complete(Err(format!("HTTP {method} error: {e}"))),
        }
    });
}

/// Send an asynchronous HTTP POST request in a background thread.
pub fn http_post_async<F>(url: String, body: String, on_complete: F)
where
    F: FnOnce(Result<(u16, String), String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(HTTP_TIMEOUT)
            .build();

        match agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("User-Agent", "Quill-Server/1.0")
            .send_string(&body)
        {
            Ok(response) => {
                let status = response.status();
                let text = response.into_string().unwrap_or_default();
                on_complete(Ok((status, text)));
            }
            Err(e) => {
                on_complete(Err(format!("HTTP POST error: {e}")));
            }
        }
    });
}

/// Send an asynchronous HTTP GET request in a background thread.
pub fn http_get_async<F>(url: String, on_complete: F)
where
    F: FnOnce(Result<(u16, String), String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(HTTP_TIMEOUT)
            .build();

        match agent
            .get(&url)
            .set("User-Agent", "Quill-Server/1.0")
            .call()
        {
            Ok(response) => {
                let status = response.status();
                let text = response.into_string().unwrap_or_default();
                on_complete(Ok((status, text)));
            }
            Err(e) => {
                on_complete(Err(format!("HTTP GET error: {e}")));
            }
        }
    });
}

/// Send a message to a Discord Webhook (DiscordSRV style notifications).
pub fn send_discord_webhook(webhook_url: &str, content: &str, username: Option<&str>) {
    let url = webhook_url.to_string();
    let mut payload = serde_json::json!({
        "content": content,
    });

    if let Some(user) = username {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("username".to_string(), serde_json::Value::String(user.to_string()));
        }
    }

    let body = payload.to_string();
    http_post_async(url, body, |res| {
        if let Err(e) = res {
            log::warn!("[Quill HTTP] Discord webhook error: {e}");
        }
    });
}
