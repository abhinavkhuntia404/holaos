//! HOLA OS Design System 1.0 — Graphical Network Manager (FR-712)
//! Displays live NIC status, IP/MAC/Gateway/DNS/Netmask, traffic counters,
//! ARP neighbors, DHCP renewal, Static IP configuration, and ICMP diagnostics.

#![allow(dead_code)]
extern crate alloc;
use alloc::format;
use alloc::string::String;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;
use crate::net::{
    net_arp_entries, net_dhcp, net_ping, net_set_static, net_snapshot, Ipv4Address,
};
use super::super::window::TITLEBAR_HEIGHT;

pub struct NetworkManagerApp {
    pub window_id: u32,
    pub selected_tab: usize, // 0 = Status, 1 = Diagnostics & ARP, 2 = Configuration
    pub status_msg: String,
}

impl NetworkManagerApp {
    pub fn new(window_id: u32) -> Self {
        Self {
            window_id,
            selected_tab: 0,
            status_msg: String::from("Ready"),
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        // Sidebar (width = 140px)
        let sidebar_w = 140;
        canvas.fill_rect(0, 0, sidebar_w, content_h, theme.secondary_surface);
        canvas.fill_rect(sidebar_w - 1, 0, 1, content_h, theme.borders);

        const TABS: [&str; 3] = ["Status", "Diagnostics", "Config"];
        let tab_h = 34;
        for (i, name) in TABS.iter().enumerate() {
            let ty = 14 + (i * tab_h);
            if i == self.selected_tab {
                canvas.fill_rounded_rect(8, ty, sidebar_w - 16, 28, 4, theme.selection);
                canvas.draw_string(18, ty + 6, name, theme.accent, None);
            } else {
                canvas.draw_string(18, ty + 6, name, theme.secondary_text, None);
            }
        }

        let snap = net_snapshot();
        let cx = sidebar_w + 20;
        let mut cy = 16;

        match self.selected_tab {
            0 => {
                canvas.draw_string(cx, cy, "Network Interface Status", theme.accent, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 20, 1, theme.borders);
                cy += 12;

                let link_str = if snap.link_up { "CONNECTED (UP)" } else { "DISCONNECTED" };
                let link_col = if snap.link_up { theme.success } else { theme.error };

                canvas.draw_string(cx, cy, &format!("Interface:  {}", snap.iface_name), theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("Link State: {}", link_str), link_col, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("MAC Addr:   {}", snap.mac), theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("IPv4 Addr:  {}", snap.ip), theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("Netmask:    {}", snap.netmask), theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("Gateway:    {}", snap.gateway), theme.primary_text, None);
                cy += FONT_HEIGHT + 6;
                canvas.draw_string(cx, cy, &format!("DNS Server: {}", snap.dns), theme.primary_text, None);
                cy += FONT_HEIGHT + 12;

                canvas.fill_rect(cx, cy, win_w - cx - 20, 1, theme.borders);
                cy += 10;
                canvas.draw_string(
                    cx,
                    cy,
                    &format!("RX: {} pkts ({} B) | TX: {} pkts ({} B)", snap.rx_packets, snap.rx_bytes, snap.tx_packets, snap.tx_bytes),
                    theme.secondary_text,
                    None,
                );
            }
            1 => {
                canvas.draw_string(cx, cy, "Network Diagnostics & ARP", theme.accent, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 20, 1, theme.borders);
                cy += 12;

                // Ping Gateway Button
                canvas.fill_rounded_rect(cx, cy, 180, 28, 6, theme.accent);
                canvas.draw_string(cx + 18, cy + 7, "Ping Gateway", Color(0xFFFFFF), None);
                cy += 40;

                canvas.draw_string(cx, cy, &format!("Result: {}", self.status_msg), theme.primary_text, None);
                cy += FONT_HEIGHT + 12;

                canvas.draw_string(cx, cy, "ARP Neighbor Cache:", theme.secondary_text, None);
                cy += FONT_HEIGHT + 6;

                let arps = net_arp_entries();
                if arps.is_empty() {
                    canvas.draw_string(cx + 8, cy, "(no ARP entries)", theme.secondary_text, None);
                } else {
                    for (ip, mac) in arps.iter().take(5) {
                        canvas.draw_string(cx + 8, cy, &format!("{} -> {}", ip, mac), theme.primary_text, None);
                        cy += FONT_HEIGHT + 4;
                    }
                }
            }
            _ => {
                canvas.draw_string(cx, cy, "IPv4 Configuration Mode", theme.accent, None);
                cy += FONT_HEIGHT + 8;
                canvas.fill_rect(cx, cy, win_w - cx - 20, 1, theme.borders);
                cy += 14;

                // Button 1: Renew DHCP
                canvas.fill_rounded_rect(cx, cy, 210, 28, 6, theme.accent);
                canvas.draw_string(cx + 16, cy + 7, "Renew DHCP Lease", Color(0xFFFFFF), None);
                cy += 40;

                // Button 2: Apply Static IP
                canvas.fill_rounded_rect(cx, cy, 210, 28, 6, theme.secondary_surface);
                canvas.draw_rounded_rect(cx, cy, 210, 28, 6, theme.borders);
                canvas.draw_string(cx + 16, cy + 7, "Set Static (10.0.2.20)", theme.primary_text, None);
                cy += 44;

                canvas.draw_string(cx, cy, &format!("Status: {}", self.status_msg), theme.secondary_text, None);
            }
        }
    }

    pub fn handle_click(&mut self, local_x: usize, local_y: usize) {
        if local_x < 140 && local_y >= 14 {
            let idx = (local_y - 14) / 34;
            if idx < 3 {
                self.selected_tab = idx;
            }
            return;
        }

        let cx = 160;
        match self.selected_tab {
            1 => {
                // Ping Gateway button at (cx, 44..72)
                if local_x >= cx && local_x <= cx + 180 && local_y >= 44 && local_y <= 76 {
                    let gw = net_snapshot().gateway;
                    let target = if gw == Ipv4Address::UNSPECIFIED {
                        String::from("127.0.0.1")
                    } else {
                        format!("{}", gw)
                    };
                    self.status_msg = match net_ping(&target, 1) {
                        Ok((ip, rtt)) => format!("Reply from {}: time={} ms", ip, rtt),
                        Err(e) => format!("{}", e),
                    };
                }
            }
            2 => {
                // Renew DHCP button at (cx, 46..74)
                if local_x >= cx && local_x <= cx + 210 && local_y >= 46 && local_y <= 74 {
                    self.status_msg = match net_dhcp() {
                        Ok(ip) => format!("DHCP bound: {}", ip),
                        Err(e) => format!("DHCP err: {}", e),
                    };
                } else if local_x >= cx && local_x <= cx + 210 && local_y >= 86 && local_y <= 114 {
                    net_set_static(
                        Ipv4Address::new(10, 0, 2, 20),
                        Ipv4Address::new(255, 255, 255, 0),
                        Ipv4Address::new(10, 0, 2, 2),
                        Ipv4Address::new(10, 0, 2, 3),
                    );
                    self.status_msg = String::from("Static IP 10.0.2.20 applied");
                }
            }
            _ => {}
        }
    }
}
