//! HOLA OS Design System 1.0 — Native HOLA Web Browser
//! Supports about:hola local pages and live HTTP/1.0 fetching over DNS + BSD TCP Sockets,
//! with lightweight HTML tag stripping, title extraction, and word-wrapped rendering.

#![allow(dead_code)]

extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use crate::net::net_dns_lookup;
use crate::net::socket::{close, connect, recv, send, socket, SocketAddr, SocketDomain, SocketType};
use super::super::window::TITLEBAR_HEIGHT;

pub struct BrowserApp {
    pub window_id: u32,
    pub url_input: String,
    pub page_title: String,
    pub status_text: String,
    pub lines: Vec<String>,
    pub scroll_offset: usize,
}

impl BrowserApp {
    pub fn new(window_id: u32) -> Self {
        let mut app = Self {
            window_id,
            url_input: String::from("about:hola"),
            page_title: String::from("Welcome to HOLA Browser"),
            status_text: String::from("Ready"),
            lines: Vec::new(),
            scroll_offset: 0,
        };
        app.navigate("about:hola");
        app
    }

    pub fn handle_char(&mut self, ch: char) {
        match ch {
            '\r' | '\n' => {
                let target = self.url_input.clone();
                self.navigate(&target);
            }
            '\x08' | '\x7F' => {
                self.url_input.pop();
            }
            '\x03' => {
                let txt = self.url_input.clone();
                crate::gui::copy_text(&txt);
                self.status_text = String::from("Copied URL to clipboard");
            }
            '\x16' => {
                let pasted = crate::gui::paste_text();
                for p in pasted.chars() {
                    if p >= ' ' && p <= '~' && self.url_input.len() < 72 {
                        self.url_input.push(p);
                    }
                }
                self.status_text = String::from("Pasted from clipboard");
            }
            c => {
                if c >= ' ' && c <= '~' && self.url_input.len() < 72 {
                    self.url_input.push(c);
                }
            }
        }
    }

    pub fn navigate(&mut self, raw_url: &str) {
        let url = raw_url.trim();
        self.url_input = String::from(url);
        self.scroll_offset = 0;

        if url.is_empty() || url == "about:hola" {
            self.load_about_hola();
            return;
        }
        if url == "about:network" {
            self.load_about_network();
            return;
        }

        // Parse http://host[:port][/path]
        let stripped = url
            .strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"))
            .unwrap_or(url);

        let (host_port, path) = match stripped.find('/') {
            Some(idx) => (&stripped[..idx], &stripped[idx..]),
            None => (stripped, "/"),
        };

        let (host, port) = match host_port.find(':') {
            Some(idx) => {
                let p = host_port[idx + 1..].parse::<u16>().unwrap_or(80);
                (&host_port[..idx], p)
            }
            None => (host_port, 80),
        };

        self.status_text = format!("Resolving {}...", host);
        let ip = match net_dns_lookup(host) {
            Ok(ip) => ip,
            Err(e) => {
                self.page_title = String::from("DNS Resolution Failed");
                self.status_text = format!("{}", e);
                self.lines = alloc::vec![
                    format!("Could not resolve host: {}", host),
                    format!("Error: {}", e),
                    String::from(""),
                    String::from("Tip: Try 'about:hola', 'about:network', or a local HTTP server IP."),
                ];
                return;
            }
        };

        self.status_text = format!("Connecting to {}:{}...", ip, port);
        let fd = match socket(SocketDomain::AfInet, SocketType::SockStream) {
            Ok(fd) => fd,
            Err(e) => {
                self.status_text = format!("{}", e);
                return;
            }
        };

        if let Err(e) = connect(fd, SocketAddr { ip, port }) {
            let _ = close(fd);
            self.page_title = String::from("Connection Failed");
            self.status_text = format!("{}", e);
            self.lines = alloc::vec![
                format!("Failed to connect to {} ({}:{})", host, ip, port),
                format!("Error: {}", e),
                String::from(""),
                String::from("Note: QEMU user-mode networking requires an active HTTP server on the target IP."),
            ];
            return;
        }

        let req = format!(
            "GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: HOLA-Browser/1.0\r\nConnection: close\r\n\r\n",
            path, host
        );
        if let Err(e) = send(fd, req.as_bytes()) {
            let _ = close(fd);
            self.status_text = format!("{}", e);
            return;
        }

        let mut raw_resp = Vec::new();
        let mut buf = [0u8; 1024];
        for _ in 0..80_000 {
            if let Ok(n) = recv(fd, &mut buf) {
                if n > 0 {
                    raw_resp.extend_from_slice(&buf[..n]);
                    if raw_resp.len() >= 32768 {
                        break;
                    }
                }
            }
            unsafe { core::arch::asm!("pause"); }
        }
        let _ = close(fd);

        if raw_resp.is_empty() {
            self.page_title = String::from("Empty Response");
            self.status_text = String::from("No data received");
            self.lines = alloc::vec![String::from("Server closed connection without sending data.")];
            return;
        }

        let body_bytes = if let Some(pos) = raw_resp.windows(4).position(|w| w == b"\r\n\r\n") {
            &raw_resp[pos + 4..]
        } else {
            &raw_resp[..]
        };

        let text = core::str::from_utf8(body_bytes).unwrap_or("[Binary or non-UTF8 response]");
        self.page_title = format!("{} - HOLA Browser", host);
        self.status_text = format!("Loaded {} bytes from {}", body_bytes.len(), ip);
        self.lines = render_html_to_lines(text, 68);
    }

    fn load_about_hola(&mut self) {
        let snap = crate::net::net_snapshot();
        self.page_title = String::from("HOLA Browser - Start Page");
        self.status_text = format!("Local | Net: {} ({})", snap.iface_name, snap.ip);
        self.lines = alloc::vec![
            String::from("HOLA OS Native Web Browser 1.0"),
            String::from("------------------------------------------------------------"),
            String::from("Built on HOLA's independent TCP/IP, DNS & BSD Socket stack."),
            String::from(""),
            String::from("Quick Navigation:"),
            String::from("  * Type any URL or IP in the address bar and press Enter"),
            String::from("  * Click quick bookmarks above: [about:hola] [about:network]"),
            String::from("  * Example: http://10.0.2.2:8000/ (host machine HTTP server)"),
            String::from(""),
            format!("Active Interface : {} (MAC {})", snap.iface_name, snap.mac),
            format!("IPv4 / Gateway   : {} / {}", snap.ip, snap.gateway),
            format!("DNS Resolver     : {}", snap.dns),
        ];
    }

    fn load_about_network(&mut self) {
        let snap = crate::net::net_snapshot();
        self.page_title = String::from("Network Diagnostics - HOLA Browser");
        self.status_text = String::from("Local Diagnostics");
        self.lines = alloc::vec![
            String::from("HOLA NetStack 1.0 Diagnostics"),
            String::from("------------------------------------------------------------"),
            format!("Interface : {} (Link: {})", snap.iface_name, if snap.link_up { "UP" } else { "DOWN" }),
            format!("IPv4      : {} / {}", snap.ip, snap.netmask),
            format!("Gateway   : {}", snap.gateway),
            format!("DNS       : {}", snap.dns),
            format!("RX/TX     : {} RX pkts ({} B) | {} TX pkts ({} B)", snap.rx_packets, snap.rx_bytes, snap.tx_packets, snap.tx_bytes),
        ];
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Top Toolbar (Address bar + Go + Home)
        canvas.fill_rect(0, 0, win_w, 44, theme.secondary_surface);
        canvas.fill_rect(0, 44, win_w, 1, theme.borders);

        // [Home] button
        canvas.fill_rounded_rect(10, 8, 52, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(10, 8, 52, 28, 6, theme.borders);
        canvas.draw_string(20, 15, "Home", theme.primary_text, None);

        // Address Bar Input
        let addr_x = 70;
        let addr_w = win_w.saturating_sub(268);
        canvas.fill_rounded_rect(addr_x, 8, addr_w, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(addr_x, 8, addr_w, 28, 6, theme.accent);
        let url_display = format!("{}_", self.url_input);
        canvas.draw_string(addr_x + 10, 15, &url_display, theme.primary_text, None);

        // [Copy] button
        let copy_x = win_w.saturating_sub(190);
        canvas.fill_rounded_rect(copy_x, 8, 54, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(copy_x, 8, 54, 28, 6, theme.borders);
        canvas.draw_string(copy_x + 10, 15, "Copy", theme.primary_text, None);

        // [Paste] button
        let paste_x = win_w.saturating_sub(130);
        canvas.fill_rounded_rect(paste_x, 8, 56, 28, 6, theme.primary_surface);
        canvas.draw_rounded_rect(paste_x, 8, 56, 28, 6, theme.borders);
        canvas.draw_string(paste_x + 8, 15, "Paste", theme.primary_text, None);

        // [Go] button
        let go_x = win_w.saturating_sub(68);
        canvas.fill_rounded_rect(go_x, 8, 56, 28, 6, theme.accent);
        canvas.draw_string(go_x + 19, 15, "Go", Color(0xFFFFFF), None);

        // Quick Bookmarks & Status Strip
        canvas.draw_string(14, 52, "[about:hola]  [about:network]", theme.accent, None);
        canvas.draw_string(270, 52, &self.status_text, theme.secondary_text, None);
        canvas.fill_rect(12, 72, win_w - 24, 1, theme.borders);

        // Page Viewport
        let mut cy = 82usize;
        for line in self.lines.iter().skip(self.scroll_offset) {
            if cy + FONT_HEIGHT > content_h - 8 {
                break;
            }
            let color = if line.starts_with("HOLA ") || line.starts_with("---") {
                theme.accent
            } else {
                theme.primary_text
            };
            canvas.draw_string(16, cy, line, color, None);
            cy += FONT_HEIGHT + 4;
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize, win_w: usize) {
        if local_y >= 8 && local_y <= 36 {
            let copy_x = win_w.saturating_sub(190);
            let paste_x = win_w.saturating_sub(130);
            if local_x >= 10 && local_x <= 62 {
                self.navigate("about:hola");
            } else if local_x >= copy_x && local_x <= copy_x + 54 {
                let txt = self.url_input.clone();
                crate::gui::copy_text(&txt);
                self.status_text = String::from("Copied URL to clipboard");
            } else if local_x >= paste_x && local_x <= paste_x + 56 {
                let pasted = crate::gui::paste_text();
                if !pasted.is_empty() {
                    self.url_input = pasted;
                    self.status_text = String::from("Pasted URL from clipboard");
                }
            } else if local_x >= win_w.saturating_sub(68) && local_x <= win_w.saturating_sub(12) {
                let target = self.url_input.clone();
                self.navigate(&target);
            }
        } else if local_y >= 48 && local_y <= 68 {
            if local_x >= 14 && local_x <= 118 {
                self.navigate("about:hola");
            } else if local_x >= 124 && local_x <= 250 {
                self.navigate("about:network");
            }
        }
    }
}

/// Lightweight HTML-to-text formatter for the native browser viewport
fn render_html_to_lines(html: &str, max_cols: usize) -> Vec<String> {
    let mut plain = String::new();
    let mut in_tag = false;
    let mut in_script_or_style = false;
    let mut tag_buf = String::new();

    for ch in html.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if ch == '>' && in_tag {
            in_tag = false;
            let t = tag_buf.trim().to_ascii_lowercase();
            if t.starts_with("script") || t.starts_with("style") {
                in_script_or_style = true;
            } else if t.starts_with("/script") || t.starts_with("/style") {
                in_script_or_style = false;
            } else if t == "br" || t == "br/" || t.starts_with("p") || t.starts_with("/p") || t.starts_with("h") || t.starts_with("/h") || t.starts_with("li") || t.starts_with("div") {
                if !plain.ends_with('\n') {
                    plain.push('\n');
                }
            }
        } else if in_tag {
            if tag_buf.len() < 32 {
                tag_buf.push(ch);
            }
        } else if !in_script_or_style {
            if ch == '\r' {
                continue;
            }
            plain.push(ch);
        }
    }

    let mut lines = Vec::new();
    for raw_line in plain.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if !lines.last().map_or(false, |l: &String| l.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.len() + 1 + word.len() <= max_cols {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = String::from(word);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}
