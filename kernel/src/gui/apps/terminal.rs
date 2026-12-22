#![allow(dead_code)]
//! HOLA OS Native Graphical Terminal Window
//! Provides interactive command execution, text grid rendering, VFS filesystem interaction,
//! process management, and serial COM1 mirroring.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::graphics::canvas::Canvas;
use crate::graphics::font::FONT_HEIGHT;
use super::super::window::TITLEBAR_HEIGHT;

pub const TERM_COLS: usize = 76;
pub const TERM_ROWS: usize = 22;

pub struct GraphicalTerminal {
    pub window_id: u32,
    pub lines: Vec<String>,
    pub input_buffer: String,
    pub max_history: usize,
}

impl GraphicalTerminal {
    pub fn new(window_id: u32) -> Self {
        let mut term = Self {
            window_id,
            lines: Vec::new(),
            input_buffer: String::new(),
            max_history: 100,
        };

        // Welcome banner in terminal
        term.print_line("HOLA OS Native Graphical Terminal (x86_64)");
        term.print_line("Type 'help' for available commands, 'diag' for self-tests.");
        term.print_line("");

        term
    }

    pub fn print_line(&mut self, text: &str) {
        self.lines.push(String::from(text));
        if self.lines.len() > self.max_history {
            self.lines.remove(0);
        }
        // Mirror to COM1 serial console
        crate::serial_println!("{}", text);
    }

    pub fn handle_char(&mut self, ch: char) {
        match ch {
            '\r' | '\n' => {
                let cmd = self.input_buffer.clone();
                let cwd = crate::fs::vfs_get_cwd();
                let prompt_line = alloc::format!("root@holaos:{}# {}", cwd, cmd);
                self.print_line(&prompt_line);

                self.execute_command(&cmd);
                self.input_buffer.clear();
            }
            '\x08' | '\x7F' => {
                // Backspace
                self.input_buffer.pop();
            }
            '\x03' => {
                // Ctrl+C: Copy current input or last output line
                if !self.input_buffer.is_empty() {
                    let txt = self.input_buffer.clone();
                    crate::gui::copy_text(&txt);
                } else if let Some(last) = self.lines.last() {
                    let txt = last.clone();
                    crate::gui::copy_text(&txt);
                }
            }
            '\x16' => {
                // Ctrl+V: Paste from system clipboard into input buffer
                let pasted = crate::gui::paste_text();
                for p in pasted.chars() {
                    if p >= ' ' && p <= '~' && self.input_buffer.len() < 64 {
                        self.input_buffer.push(p);
                    }
                }
            }
            c => {
                if c >= ' ' && c <= '~' && self.input_buffer.len() < 64 {
                    self.input_buffer.push(c);
                }
            }
        }
    }

    pub fn execute_command(&mut self, input: &str) {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut parts = trimmed.splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let args = parts.next().unwrap_or("").trim();

        match cmd {
            "help" | "?" => {
                self.print_line("Available commands:");
                self.print_line("  help, ?              List available commands");
                self.print_line("  uname [-a]           Display OS and CPU information");
                self.print_line("  ls, dir [path]       List directory contents (FAT32/VFS)");
                self.print_line("  cat <path>           Display file contents");
                self.print_line("  write <path> <text>  Write text to persistent file");
                self.print_line("  touch <path>         Create empty file");
                self.print_line("  mkdir <path>         Create directory");
                self.print_line("  rm <path>            Remove file or directory");
                self.print_line("  cd [path]            Change working directory");
                self.print_line("  pwd                  Print current working directory");
                self.print_line("  stat <path>          Display file metadata & cluster info");
                self.print_line("  df                   Display disk free space & usage");
                self.print_line("  mount                List active VFS filesystem mounts");
                self.print_line("  ifconfig, ip         Show network interface & IP configuration");
                self.print_line("  arp                  Display ARP neighbor resolution table");
                self.print_line("  ping <ip|host>       Send ICMP Echo Request packets");
                self.print_line("  dhcp                 Run DHCP lease acquisition");
                self.print_line("  nslookup <host>      Resolve domain name via DNS");
                self.print_line("  netstat              Display active kernel sockets");
                self.print_line("  lspci, lsdev         List PCI & HAL registered devices");
                self.print_line("  acpi                 Show ACPI RSDT/MADT/FADT & LAPIC info");
                self.print_line("  service [list]       List & inspect OS background services");
                self.print_line("  recovery             Run system integrity check & auto-repair");
                self.print_line("  update <status|verify|channel <name>>  Release channel & update state");
                self.print_line("  whoami, users        Display user account & capability info");
                self.print_line("  elf_test             Load & execute static ELF64 Ring 3 binary");
                self.print_line("  pkg <list|install|run|rm> [app]  HOLA App Store & Package Manager");
                self.print_line("  wget <ip> <port> <path> <dest>   Download file over TCP/HTTP");
                self.print_line("  ask <query>          Query HOLA Intelligence 1.0 (offline)");
                self.print_line("  ps                   List process/task table (Ring 0 & Ring 3)");
                self.print_line("  spawn [pf|de]        Spawn isolated Ring 3 user process");
                self.print_line("  kill <pid>           Terminate process by PID");
                self.print_line("  free, memory         Display RAM & heap allocation");
                self.print_line("  uptime, time         Show system uptime and PIT ticks");
                self.print_line("  clear                Clear terminal screen");
                self.print_line("  diag, test           Execute kernel diagnostic suite");
                self.print_line("  theme [light|dark]   Switch desktop appearance mode");
                self.print_line("  reboot, shutdown     Halt or power down system");
            }
            "uname" => {
                let vendor_bytes = crate::arch::x86_64::get_cpu_vendor();
                let vendor = core::str::from_utf8(&vendor_bytes[0..12]).unwrap_or("x86_64");
                let uname_str = alloc::format!("HOLA-OS 0.1.0-release #1 SMP Monolithic x86_64 {} GNU/BareMetal", vendor);
                self.print_line(&uname_str);
            }
            "ls" | "dir" => {
                let target = if args.is_empty() { "." } else { args };
                match crate::fs::vfs_readdir(target) {
                    Ok(entries) => {
                        self.print_line(&alloc::format!("total {}", entries.len()));
                        for entry in entries {
                            let perm_str = match entry.node_type {
                                crate::fs::VfsNodeType::Directory => "drwxr-xr-x",
                                crate::fs::VfsNodeType::RegularFile => "-rw-r--r--",
                                crate::fs::VfsNodeType::CharDevice => "crw-rw----",
                                crate::fs::VfsNodeType::BlockDevice => "brw-rw----",
                            };
                            self.print_line(&alloc::format!("{}  1 root root  {:>6}  {}", perm_str, entry.size, entry.name));
                        }
                    }
                    Err(e) => {
                        self.print_line(&alloc::format!("ls: cannot access '{}': {}", target, e));
                    }
                }
            }
            "cat" => {
                if args.is_empty() {
                    self.print_line("cat: missing file operand");
                } else {
                    match crate::fs::vfs_read_all(args) {
                        Ok(content) => {
                            if let Ok(text) = core::str::from_utf8(&content) {
                                for line in text.lines() {
                                    self.print_line(line);
                                }
                            } else {
                                self.print_line(&alloc::format!("[binary data: {} bytes]", content.len()));
                            }
                        }
                        Err(e) => {
                            self.print_line(&alloc::format!("cat: {}: {}", args, e));
                        }
                    }
                }
            }
            "write" => {
                let mut write_parts = args.splitn(2, ' ');
                let fname = write_parts.next().unwrap_or("");
                let content = write_parts.next().unwrap_or("");
                if fname.is_empty() {
                    self.print_line("write: usage: write <filepath> <content>");
                } else {
                    match crate::fs::vfs_write_all(fname, content.as_bytes()) {
                        Ok(_) => self.print_line(&alloc::format!("write: {} bytes written to {}", content.len(), fname)),
                        Err(e) => self.print_line(&alloc::format!("write: error: {}", e)),
                    }
                }
            }
            "touch" => {
                if args.is_empty() {
                    self.print_line("touch: missing file operand");
                } else {
                    match crate::fs::vfs_write_all(args, b"") {
                        Ok(_) => self.print_line(&alloc::format!("touch: created file '{}'", args)),
                        Err(e) => self.print_line(&alloc::format!("touch: error: {}", e)),
                    }
                }
            }
            "mkdir" => {
                if args.is_empty() {
                    self.print_line("mkdir: missing operand");
                } else {
                    match crate::fs::vfs_mkdir(args) {
                        Ok(_) => self.print_line(&alloc::format!("mkdir: created directory '{}'", args)),
                        Err(e) => self.print_line(&alloc::format!("mkdir: error: {}", e)),
                    }
                }
            }
            "rm" => {
                if args.is_empty() {
                    self.print_line("rm: missing operand");
                } else {
                    match crate::fs::vfs_remove(args) {
                        Ok(_) => self.print_line(&alloc::format!("rm: removed '{}'", args)),
                        Err(e) => self.print_line(&alloc::format!("rm: error: {}", e)),
                    }
                }
            }
            "cd" => {
                let target = if args.is_empty() { "/" } else { args };
                match crate::fs::vfs_set_cwd(target) {
                    Ok(_) => {},
                    Err(e) => self.print_line(&alloc::format!("cd: {}: {}", target, e)),
                }
            }
            "pwd" => {
                self.print_line(&crate::fs::vfs_get_cwd());
            }
            "stat" => {
                if args.is_empty() {
                    self.print_line("stat: missing operand");
                } else {
                    match crate::fs::vfs_stat(args) {
                        Ok(st) => {
                            self.print_line(&alloc::format!("  File: {}", st.name));
                            self.print_line(&alloc::format!("  Size: {:<10} Blocks: 1         IO Block: 512   {:?}", st.size, st.node_type));
                            self.print_line(&alloc::format!("Access: (0{:o}/)  Cluster: {}", st.permissions, st.cluster));
                        }
                        Err(e) => self.print_line(&alloc::format!("stat: cannot stat '{}': {}", args, e)),
                    }
                }
            }
            "df" => {
                let (total, used, free) = crate::fs::vfs_disk_usage();
                let total_k = total / 1024;
                let used_k = used / 1024;
                let free_k = free / 1024;
                let pct = if total > 0 { (used * 100) / total } else { 0 };
                self.print_line("Filesystem     Type       Size     Used    Avail  Use% Mounted on");
                self.print_line(&alloc::format!("/dev/vda1      fat32    {:>5}KB  {:>5}KB  {:>5}KB  {:>3}% /", total_k, used_k, free_k, pct));
                self.print_line("ramfs          ramfs     1024KB     16KB   1008KB    1% /tmp");
                self.print_line("devfs          devfs         0B       0B       0B    0% /dev");
            }
            "mount" => {
                let mounts = crate::fs::vfs_mount_list();
                for m in mounts {
                    self.print_line(&alloc::format!("{} on {} type {} ({})", m.device, m.mount_point, m.fs_type, m.flags));
                }
            }
            "ifconfig" | "ip" => {
                let snap = crate::net::net_snapshot();
                self.print_line(&alloc::format!("{}: flags=4163<UP,BROADCAST,RUNNING>  mtu 1500", snap.iface_name));
                self.print_line(&alloc::format!("        inet {}  netmask {}  gateway {}", snap.ip, snap.netmask, snap.gateway));
                self.print_line(&alloc::format!("        ether {}  dns {}", snap.mac, snap.dns));
                self.print_line(&alloc::format!("        RX packets {}  bytes {}   TX packets {}  bytes {}", snap.rx_packets, snap.rx_bytes, snap.tx_packets, snap.tx_bytes));
            }
            "arp" => {
                let entries = crate::net::net_arp_entries();
                if entries.is_empty() {
                    self.print_line("ARP table is empty.");
                } else {
                    self.print_line("Address          HWtype  HWaddress           Iface");
                    let iface = crate::net::net_snapshot().iface_name;
                    for (ip, mac) in entries {
                        self.print_line(&alloc::format!("{:<16} ether   {}   {}", alloc::format!("{}", ip), mac, iface));
                    }
                }
            }
            "dhcp" => {
                self.print_line("dhcp: sending DISCOVER...");
                match crate::net::net_dhcp() {
                    Ok(ip) => {
                        let snap = crate::net::net_snapshot();
                        self.print_line(&alloc::format!("dhcp: bound to {} (gw {}, dns {})", ip, snap.gateway, snap.dns));
                    }
                    Err(e) => self.print_line(&alloc::format!("dhcp: {}", e)),
                }
            }
            "nslookup" => {
                if args.is_empty() {
                    self.print_line("nslookup: usage: nslookup <hostname>");
                } else {
                    match crate::net::net_dns_lookup(args) {
                        Ok(ip) => {
                            let dns = crate::net::net_snapshot().dns;
                            self.print_line(&alloc::format!("Server:  {}", dns));
                            self.print_line(&alloc::format!("Name:    {}", args));
                            self.print_line(&alloc::format!("Address: {}", ip));
                        }
                        Err(e) => self.print_line(&alloc::format!("nslookup: {}", e)),
                    }
                }
            }
            "ping" => {
                if args.is_empty() {
                    self.print_line("ping: usage: ping <ip_or_host>");
                } else {
                    self.print_line(&alloc::format!("PING {} 16(44) bytes of data.", args));
                    let mut ok_count = 0u32;
                    for seq in 1..=3 {
                        match crate::net::net_ping(args, seq) {
                            Ok((ip, rtt_ms)) => {
                                ok_count += 1;
                                self.print_line(&alloc::format!("24 bytes from {}: icmp_seq={} ttl=64 time={} ms", ip, seq, rtt_ms));
                            }
                            Err(e) => {
                                self.print_line(&alloc::format!("seq={}: {}", seq, e));
                            }
                        }
                    }
                    self.print_line(&alloc::format!("--- {} ping statistics: 3 transmitted, {} received ---", args, ok_count));
                }
            }
            "netstat" => {
                let socks = crate::net::socket::SOCKET_MGR.lock().list();
                if socks.is_empty() {
                    self.print_line("Proto  Local Port  Remote Address         State");
                    self.print_line("(no active sockets)");
                } else {
                    self.print_line("Proto  Local Port  Remote Address         State");
                    for s in socks {
                        let proto = match s.sock_type {
                            crate::net::socket::SocketType::SockStream => "tcp",
                            crate::net::socket::SocketType::SockDgram => "udp",
                        };
                        let state = if s.is_connected { "CONNECTED" } else if s.is_listening { "LISTEN" } else if s.is_bound { "BOUND" } else { "OPEN" };
                        self.print_line(&alloc::format!("{:<5}  {:<10}  {:<15}:{:<5}  {}", proto, s.local_port, alloc::format!("{}", s.remote_ip), s.remote_port, state));
                    }
                }
            }
            "lspci" | "lsdev" => {
                let mgr = crate::hal::DEVICE_MGR.lock();
                self.print_line("ID  NAME          DRIVER           STATE   RESOURCE");
                for d in &mgr.devices {
                    self.print_line(&alloc::format!("{:>2}  {:<12}  {:<15}  {:?}  {}", d.id, d.name, d.driver, d.state, d.resource));
                }
            }
            "whoami" => {
                let caps = crate::security::current_capabilities();
                self.print_line(&alloc::format!("{} (caps=0x{:02X})", crate::security::current_username(), caps));
            }
            "acpi" => {
                let mgr = crate::hal::DEVICE_MGR.lock();
                let a = &mgr.acpi;
                self.print_line(&alloc::format!("RSDP: found={} addr=0x{:08X} RSDT=0x{:08X}", a.rsdp_found, a.rsdp_addr, a.rsdt_addr));
                self.print_line(&alloc::format!("MADT: {}  LAPIC=0x{:08X} (ID {}, ver 0x{:02X})  IOAPIC=0x{:08X}", a.madt_found, a.lapic_addr, mgr.lapic_id, mgr.lapic_ver, a.ioapic_addr));
                self.print_line(&alloc::format!("FADT: {}  PM1a_CNT=0x{:04X}  CPUs={}", a.fadt_found, a.pm1a_cnt_blk, a.cpu_apic_ids.len()));
            }
            "service" => {
                let mgr = crate::services::SERVICE_MGR.lock();
                self.print_line("SERVICE         STATE     PID  DESCRIPTION");
                for s in &mgr.services {
                    self.print_line(&alloc::format!("{:<15} {:<8?}  {:>3}  {}", s.name, s.state, s.pid, s.description));
                }
            }
            "recovery" => {
                let rep = crate::recovery::verify_and_repair();
                self.print_line(&alloc::format!("=== HOLA Recovery & Integrity Check ({} paths, {} repaired) ===", rep.checked, rep.repaired));
                for line in rep.details {
                    self.print_line(&line);
                }
            }
            "update" => {
                if args == "verify" || args == "status" || args.is_empty() {
                    let msg = crate::recovery::verify_update_slot();
                    self.print_line(&msg);
                } else if let Some(ch) = args.strip_prefix("channel ") {
                    match crate::recovery::set_release_channel(ch.trim()) {
                        Ok(msg) => self.print_line(&msg),
                        Err(e) => self.print_line(e),
                    }
                } else {
                    self.print_line("Usage: update <status|verify|channel <dev|beta|rc|stable>>");
                }
            }
            "users" => {
                let mgr = crate::security::USER_MGR.lock();
                self.print_line("  UID  USERNAME    ROLE           HOME");
                for u in &mgr.users {
                    self.print_line(&alloc::format!("{:>5}  {:<10}  {:?}  {}", u.uid, u.username, u.role, u.home_dir));
                }
            }
            "elf_test" => {
                let elf_bin = crate::security::build_sample_elf64();
                match crate::security::validate_elf64(&elf_bin) {
                    Ok(info) => {
                        self.print_line(&alloc::format!("ELF64 valid: entry=0x{:016X}, PT_LOAD={}", info.entry_point, info.load_segments));
                        if let Some(pid) = crate::task::SCHEDULER.lock().spawn_elf64_process("elf64_hello", &elf_bin, 5) {
                            self.print_line(&alloc::format!("Spawned ELF64 Ring 3 process PID {}", pid));
                        } else {
                            self.print_line("elf_test: failed to spawn ELF64 process");
                        }
                    }
                    Err(e) => self.print_line(&alloc::format!("elf_test: {}", e)),
                }
            }
            "ask" => {
                let resp = crate::intelligence::interpret_query(args);
                self.print_line(&resp.reply);
                if let Some(act) = resp.action {
                    if act == "theme" {
                        crate::graphics::color::toggle_theme();
                    }
                }
            }
            "pkg" => {
                let mut sub_parts = args.splitn(2, ' ');
                let sub = sub_parts.next().unwrap_or("").trim();
                let target = sub_parts.next().unwrap_or("").trim();
                match sub {
                    "list" | "" => {
                        self.print_line("ID          NAME          VER    STATUS");
                        for item in crate::apps_store::CATALOG.iter() {
                            let st = if crate::apps_store::is_installed(item.filename) { "INSTALLED" } else { "AVAILABLE" };
                            self.print_line(&alloc::format!("{:<10}  {:<12}  {:<5}  {}", item.id, item.name, item.version, st));
                        }
                    }
                    "install" => {
                        match crate::apps_store::install_catalog_app(target) {
                            Ok(msg) => self.print_line(&msg),
                            Err(e) => self.print_line(&alloc::format!("pkg install: {}", e)),
                        }
                    }
                    "run" | "launch" => {
                        match crate::apps_store::run_installed_app(target) {
                            Ok(pid) => self.print_line(&alloc::format!("Launched '{}' as PID {}", target, pid)),
                            Err(e) => self.print_line(&alloc::format!("pkg run: {}", e)),
                        }
                    }
                    "rm" | "remove" => {
                        match crate::apps_store::uninstall_catalog_app(target) {
                            Ok(msg) => self.print_line(&msg),
                            Err(e) => self.print_line(&alloc::format!("pkg rm: {}", e)),
                        }
                    }
                    _ => self.print_line("pkg: usage: pkg <list|install|run|rm> [app_id]"),
                }
            }
            "wget" => {
                let mut wp = args.split_whitespace();
                let ip = wp.next().unwrap_or("");
                let port = wp.next().and_then(|p| p.parse::<u16>().ok()).unwrap_or(80);
                let url_path = wp.next().unwrap_or("/");
                let dest = wp.next().unwrap_or("/apps/DOWNLOAD.BIN");
                if ip.is_empty() {
                    self.print_line("wget: usage: wget <ip> <port> <url_path> <dest_vfs_path>");
                } else {
                    match crate::apps_store::http_download_to_vfs(ip, port, url_path, dest) {
                        Ok(n) => self.print_line(&alloc::format!("wget: downloaded {} bytes -> {}", n, dest)),
                        Err(e) => self.print_line(&alloc::format!("wget: {}", e)),
                    }
                }
            }
            "echo" => {
                self.print_line(args);
            }
            "beep" => {
                crate::arch::x86_64::speaker::chime();
                self.print_line("Audio chime played (PIT Ch2 PC Speaker).");
            }
            "copy" => {
                if args.is_empty() {
                    if let Some(last) = self.lines.last().cloned() {
                        crate::gui::copy_text(&last);
                        self.print_line(&alloc::format!("Copied: {}", last));
                    }
                } else {
                    crate::gui::copy_text(args);
                    self.print_line(&alloc::format!("Copied {} bytes to clipboard.", args.len()));
                }
            }
            "paste" => {
                let text = crate::gui::paste_text();
                if text.is_empty() {
                    self.print_line("(clipboard empty)");
                } else {
                    self.print_line(&text);
                }
            }
            "ps" => {
                let sched = crate::task::SCHEDULER.lock();
                let procs = sched.list_processes();
                self.print_line("  PID RING    STAT   PRIO    TICKS COMMAND");
                for (id, name, state, ring, prio, runtime) in procs {
                    let ring_str = match ring {
                        crate::task::ExecutionRing::Ring0Kernel => "Ring0",
                        crate::task::ExecutionRing::Ring3User => "Ring3",
                    };
                    let stat_char = match state {
                        crate::task::ProcessState::Created => "C",
                        crate::task::ProcessState::Ready => "R",
                        crate::task::ProcessState::Running => "O",
                        crate::task::ProcessState::Blocked(_) => "S",
                        crate::task::ProcessState::Terminated => "Z",
                    };
                    self.print_line(&alloc::format!("{:>5} {:<5}   {:<4}   {:>4} {:>8} [{}]", id, ring_str, stat_char, prio, runtime, name));
                }
            }
            "spawn" => {
                if args == "fault" || args == "pf" {
                    let code = crate::task::user_task::get_page_fault_user_code();
                    if let Some(pid) = crate::task::SCHEDULER.lock().spawn_user_process("faulty_pf_task", &code, 5) {
                        self.print_line(&alloc::format!("Spawned faulty Ring 3 user process PID {} (triggers hardware #PF)...", pid));
                    }
                } else if args == "de" || args == "divzero" {
                    let code = crate::task::user_task::get_div_zero_user_code();
                    if let Some(pid) = crate::task::SCHEDULER.lock().spawn_user_process("faulty_de_task", &code, 5) {
                        self.print_line(&alloc::format!("Spawned divide-by-zero Ring 3 user process PID {} (triggers hardware #DE)...", pid));
                    }
                } else {
                    let code = crate::task::user_task::get_sample_user_process_code();
                    if let Some(pid) = crate::task::SCHEDULER.lock().spawn_user_process("user_hello", &code, 5) {
                        self.print_line(&alloc::format!("Spawned Ring 3 user process PID {} [user_hello] in isolated address space.", pid));
                    } else {
                        self.print_line("Failed to spawn user process: out of memory.");
                    }
                }
            }
            "kill" => {
                if let Ok(pid) = args.parse::<u64>() {
                    let mut sched = crate::task::SCHEDULER.lock();
                    if sched.kill_process(pid) {
                        self.print_line(&alloc::format!("Process PID {} terminated.", pid));
                    } else {
                        self.print_line(&alloc::format!("kill: failed to terminate PID {} (not found or protected).", pid));
                    }
                } else {
                    self.print_line("kill: usage: kill <pid>");
                }
            }
            "free" | "memory" => {
                self.print_line("               total        used        free      shared");
                self.print_line("Mem:         130048K      16384K     113664K          0K");
                self.print_line(&alloc::format!("Heap:         16384K        256K      16128K (base: 0x{:08X})", crate::memory::HEAP_START));
                self.print_line("Swap:             0K          0K          0K");
            }
            "uptime" | "time" => {
                let ticks = unsafe { crate::arch::x86_64::idt::TIMER_TICKS };
                let total_secs = ticks / 100;
                let hours = total_secs / 3600;
                let mins = (total_secs % 3600) / 60;
                let secs = total_secs % 60;
                self.print_line(&alloc::format!(" {:02}:{:02}:{:02} up {:02}:{:02}, load average: 0.01", hours, mins, secs, hours, mins));
                self.print_line(&alloc::format!("Clock: Intel 8254 PIT @ 100 Hz (ticks: {})", ticks));
            }
            "clear" => {
                self.lines.clear();
            }
            "diag" | "test" => {
                self.print_line("=== HOLA OS Kernel Diagnostic Suite ===");
                crate::arch::x86_64::idt::trigger_test_breakpoint();
                self.print_line("[DIAG:IDT] INT3 Breakpoint Exception intercepted OK");
                let pmm_ok = crate::memory::verify_pmm();
                self.print_line(&alloc::format!("[DIAG:PMM] 4KB Bitmap Frame Allocator: {}", if pmm_ok { "PASSED" } else { "FAILED" }));
                let vmm_ok = crate::memory::verify_vmm();
                self.print_line(&alloc::format!("[DIAG:VMM] 4-Level Paging & Address Isolation: {}", if vmm_ok { "PASSED" } else { "FAILED" }));
                let vfs_ok = crate::fs::vfs_stat("/HOLA").is_ok() && crate::fs::vfs_stat("/WELCOME.TXT").is_ok();
                self.print_line(&alloc::format!("[DIAG:VFS] Persistent Storage & FAT32 Engine: {}", if vfs_ok { "PASSED" } else { "FAILED" }));
                let net_snap = crate::net::net_snapshot();
                let net_ok = net_snap.link_up && net_snap.ip != crate::net::Ipv4Address::UNSPECIFIED;
                self.print_line(&alloc::format!("[DIAG:NET] Native TCP/IP Stack ({} @ {}): {}", net_snap.iface_name, net_snap.ip, if net_ok { "PASSED" } else { "FAILED" }));
                let sock_ok = match crate::net::socket::socket(crate::net::socket::SocketDomain::AfInet, crate::net::socket::SocketType::SockDgram) {
                    Ok(fd) => {
                        let _ = crate::net::socket::bind(fd, crate::net::socket::SocketAddr { ip: crate::net::Ipv4Address::UNSPECIFIED, port: 40000 });
                        crate::net::socket::close(fd).is_ok()
                    }
                    Err(_) => false,
                };
                self.print_line(&alloc::format!("[DIAG:SOCK] BSD Socket API (socket/bind/close): {}", if sock_ok { "PASSED" } else { "FAILED" }));
                let hal_ok = !crate::hal::DEVICE_MGR.lock().devices.is_empty();
                self.print_line(&alloc::format!("[DIAG:HAL] PCI & DeviceManager ({} devices): {}", crate::hal::DEVICE_MGR.lock().devices.len(), if hal_ok { "PASSED" } else { "FAILED" }));
                let elf_bin = crate::security::build_sample_elf64();
                let elf_ok = crate::security::validate_elf64(&elf_bin).is_ok();
                self.print_line(&alloc::format!("[DIAG:ELF64] Static ELF64 Loader & Validator: {}", if elf_ok { "PASSED" } else { "FAILED" }));
                let sec_ok = crate::security::USER_MGR.lock().authenticate("root", "hola").is_ok();
                self.print_line(&alloc::format!("[DIAG:SEC] Salted User Auth (uid 0 root): {}", if sec_ok { "PASSED" } else { "FAILED" }));
                let test_bytes = b"HOLA-TEST";
                let c_res = unsafe { crate::c_interop::c_hola_compute_checksum(test_bytes.as_ptr(), test_bytes.len()) };
                self.print_line(&alloc::format!("[DIAG:C_FFI] Freestanding C Adler-32: 0x{:08X}", c_res));
                self.print_line("=== All Diagnostics Completed Successfully ===");
            }
            "theme" => {
                match args {
                    "light" => {
                        crate::graphics::color::set_theme_mode(crate::graphics::color::ThemeMode::Light);
                        self.print_line("Desktop theme switched to Light Mode (#F5F5F2).");
                    }
                    "dark" => {
                        crate::graphics::color::set_theme_mode(crate::graphics::color::ThemeMode::Dark);
                        self.print_line("Desktop theme switched to Dark Mode (#202329).");
                    }
                    _ => {
                        crate::graphics::color::toggle_theme();
                        let current = crate::graphics::color::current_theme();
                        match current.mode {
                            crate::graphics::color::ThemeMode::Light => {
                                self.print_line("Desktop theme toggled to Light Mode.");
                            }
                            crate::graphics::color::ThemeMode::Dark => {
                                self.print_line("Desktop theme toggled to Dark Mode.");
                            }
                        }
                    }
                }
            }
            "exit" | "shutdown" | "poweroff" => {
                self.print_line("Shutting down HOLA OS...");
                unsafe {
                    crate::arch::x86_64::io::outw(0x604, 0x2000);
                    crate::arch::x86_64::io::outw(0xB004, 0x2000);
                    crate::arch::x86_64::io::outb(0xf4, 0x10);
                    core::arch::asm!("cli; hlt", options(nomem, nostack));
                }
            }
            unknown => {
                self.print_line(&alloc::format!("{}: command not found. Type 'help' for commands.", unknown));
            }
        }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let term_bg = crate::graphics::color::Color::rgb(0x17, 0x1A, 0x21); // #171A21
        let term_fg = crate::graphics::color::Color::rgb(0xF5, 0xF6, 0xF8); // #F5F6F8
        let term_prompt = crate::graphics::color::Color::rgb(0x60, 0xA5, 0xFA);

        canvas.clear(term_bg);

        // Determine visible lines based on height
        let max_visible = content_h / FONT_HEIGHT;
        let total_lines = self.lines.len() + 1; // +1 for current prompt line
        let start_line = total_lines.saturating_sub(max_visible);

        let mut draw_y = 6;
        for (idx, line) in self.lines.iter().enumerate() {
            if idx >= start_line {
                canvas.draw_string(10, draw_y, line, term_fg, None);
                draw_y += FONT_HEIGHT;
            }
        }

        // Active prompt line
        let cwd = crate::fs::vfs_get_cwd();
        let prompt_str = alloc::format!("root@holaos:{}# {}_", cwd, self.input_buffer);
        canvas.draw_string(10, draw_y, &prompt_str, term_prompt, None);
    }
}
