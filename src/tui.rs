use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, List, ListItem, Paragraph, Row, Table};
use ratatui::{DefaultTerminal, Frame};

use crate::cache::{Cache, MemReq};
use crate::cpu::CarcinusCpu;
use crate::isa::decode;
use crate::pipeline::CycleEvents;

#[derive(Clone, Copy, PartialEq, Eq)]
enum InspectorTab {
    DCache,
    ICache,
    Disasm,
    Ram,
}

impl InspectorTab {
    fn next(self) -> Self {
        match self {
            Self::DCache => Self::ICache,
            Self::ICache => Self::Disasm,
            Self::Disasm => Self::Ram,
            Self::Ram => Self::DCache,
        }
    }
}

struct App<F: Fn() -> CarcinusCpu> {
    cpu: CarcinusCpu,
    factory: F,
    prev_regs: [u32; 32],
    last_events: CycleEvents,
    history: Vec<String>,
    running: bool,
    tick_ms: u64,
    last_tick: Instant,
    tab: InspectorTab,
    cache_scroll: usize,
    disasm_scroll: usize,
    disasm_follow_pc: bool,
    ram_scroll: usize,
    should_quit: bool,
}

impl<F: Fn() -> CarcinusCpu> App<F> {
    fn new(factory: F) -> Self {
        let cpu = factory();
        Self {
            prev_regs: cpu.regs,
            cpu,
            factory,
            last_events: CycleEvents::default(),
            history: vec![
                "Pronto. [s] Step | [Espaço] Run | [1-4/Tab] Abas (D-Cache/I-Cache/Disasm/RAM)."
                    .into(),
            ],
            running: false,
            tick_ms: 250,
            last_tick: Instant::now(),
            tab: InspectorTab::Disasm,
            cache_scroll: 0,
            disasm_scroll: 0,
            disasm_follow_pc: true,
            ram_scroll: 0,
            should_quit: false,
        }
    }

    fn step_once(&mut self) {
        if self.cpu.halted {
            self.running = false;
            return;
        }
        self.prev_regs = self.cpu.regs;
        let ev = self.cpu.tick();
        let line = self.cpu.format_trace(&ev);
        self.history.push(line);
        if self.history.len() > 200 {
            self.history.remove(0);
        }
        if self.cpu.halted {
            self.running = false;
            self.history.push("--- HALTED (EBREAK aposentado no WB) ---".into());
        }
        self.last_events = ev;
    }

    fn reset(&mut self) {
        self.cpu = (self.factory)();
        self.prev_regs = self.cpu.regs;
        self.last_events = CycleEvents::default();
        self.history.clear();
        self.history.push("Simulador reiniciado.".into());
        self.running = false;
        self.cache_scroll = 0;
        self.disasm_scroll = 0;
        self.disasm_follow_pc = true;
        self.ram_scroll = 0;
    }

    fn scroll_active(&mut self, delta: isize) {
        match self.tab {
            InspectorTab::DCache | InspectorTab::ICache => {
                self.cache_scroll = self.cache_scroll.saturating_add_signed(delta);
            }
            InspectorTab::Disasm => {
                if self.disasm_follow_pc {
                    let base = self.cpu.ram.base_addr();
                    self.disasm_scroll = ((self.cpu.current.pc.wrapping_sub(base) / 4) as usize).saturating_sub(2);
                    self.disasm_follow_pc = false;
                }
                self.disasm_scroll = self.disasm_scroll.saturating_add_signed(delta);
            }
            InspectorTab::Ram => {
                self.ram_scroll = self.ram_scroll.saturating_add_signed(delta);
            }
        }
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| self.render(frame))?;

            let timeout = if self.running {
                Duration::from_millis(self.tick_ms).saturating_sub(self.last_tick.elapsed())
            } else {
                Duration::from_millis(50)
            };

            if event::poll(timeout)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key.code);
                    }
                }
            }

            if self.running && self.last_tick.elapsed() >= Duration::from_millis(self.tick_ms) {
                self.step_once();
                self.last_tick = Instant::now();
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char(' ') => {
                if !self.cpu.halted {
                    self.running = !self.running;
                    self.last_tick = Instant::now();
                }
            }
            KeyCode::Char('s') | KeyCode::Right | KeyCode::Enter => {
                self.running = false;
                self.step_once();
            }
            KeyCode::Char('r') => self.reset(),
            KeyCode::Tab => {
                self.tab = self.tab.next();
                self.cache_scroll = 0;
            }
            KeyCode::Char('1') => {
                self.tab = InspectorTab::DCache;
                self.cache_scroll = 0;
            }
            KeyCode::Char('2') => {
                self.tab = InspectorTab::ICache;
                self.cache_scroll = 0;
            }
            KeyCode::Char('3') => self.tab = InspectorTab::Disasm,
            KeyCode::Char('4') => self.tab = InspectorTab::Ram,
            KeyCode::Char('g') => match self.tab {
                InspectorTab::Disasm => self.disasm_follow_pc = true,
                InspectorTab::Ram => {
                    // Alterna rapidamente entre região de código (0x0000) e dados (0x0100)
                    self.ram_scroll = if self.ram_scroll == 0 { 0x0100 / 16 } else { 0 };
                }
                _ => {}
            },
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.tick_ms = (self.tick_ms.saturating_sub(50)).max(25);
            }
            KeyCode::Char('-') => {
                self.tick_ms = (self.tick_ms + 50).min(1500);
            }
            KeyCode::Char('f') => {
                self.cpu.dcache.flush(&mut self.cpu.ram);
                self.history.push("D-Cache flush executado para a RAM.".into());
            }
            KeyCode::Up | KeyCode::Char('k') => self.scroll_active(-1),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_active(1),
            KeyCode::PageUp => self.scroll_active(-8),
            KeyCode::PageDown => self.scroll_active(8),
            _ => {}
        }
    }

    fn render(&self, frame: &mut Frame) {
        let [header_area, pipe_area, body_area, footer_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
            .areas(frame.area());

        self.render_header(frame, header_area);
        self.render_pipeline(frame, pipe_area);

        let [regs_area, right_area] =
            Layout::horizontal([Constraint::Percentage(36), Constraint::Percentage(64)])
                .areas(body_area);

        let [inspector_area, log_area] =
            Layout::vertical([Constraint::Percentage(68), Constraint::Percentage(32)])
                .areas(right_area);

        self.render_registers(frame, regs_area);
        self.render_inspector(frame, inspector_area);
        self.render_log(frame, log_area);
        self.render_footer(frame, footer_area);
    }

    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let (status_txt, status_color) = if self.cpu.halted {
            (" HALTED ", Color::Red)
        } else if self.running {
            (" RUNNING ", Color::Green)
        } else {
            (" PAUSED ", Color::Yellow)
        };

        let cpi = self.cpu.stats.cycles as f64 / self.cpu.stats.retired_insts.max(1) as f64;

        let mut spans = vec![
            Span::styled(
                status_txt,
                Style::default()
                    .fg(Color::Black)
                    .bg(status_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!(
                "  Ciclo: {}  |  PC: {:#06x}  |  Inst: {}  |  CPI: {:.2}  |  BP: {:.1}%  |  Step: {}ms",
                self.cpu.stats.cycles,
                self.cpu.current.pc,
                self.cpu.stats.retired_insts,
                cpi,
                self.cpu.predictor.accuracy(),
                self.tick_ms
            )),
        ];

        if self.last_events.dcache_stall {
            spans.push(Span::styled("  [D-MISS]", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)));
        }
        if self.last_events.icache_stall {
            spans.push(Span::styled("  [I-MISS]", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)));
        }
        if self.last_events.load_use_stall {
            spans.push(Span::styled("  [LOAD-USE]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
        }
        if self.last_events.branch_flush {
            spans.push(Span::styled("  [FLUSH]", Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)));
        }

        let header = Paragraph::new(Line::from(spans)).block(
            Block::bordered()
                .title(" Carcinus-VS ")
                .border_style(Style::default().fg(Color::Cyan)),
        );
        frame.render_widget(header, area);
    }

    fn render_pipeline(&self, frame: &mut Frame, area: Rect) {
        let [if_a, id_a, ex_a, mem_a, wb_a] = Layout::horizontal([
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
        ])
            .areas(area);
        
        let if_color = if self.last_events.icache_stall || self.last_events.dcache_stall {
            Color::Red
        } else {
            Color::Cyan
        };
        let next_pred = self.cpu.predictor.predict(self.cpu.current.pc);
        let if_lines = vec![
            Line::from(format!("PC:   {:#06x}", self.cpu.current.pc)),
            Line::from(format!("Pred: {:#06x}", next_pred)),
            Line::from(if self.last_events.icache_stall {
                Span::styled("STALL (I-Miss)", Style::default().fg(Color::Red))
            } else if self.last_events.dcache_stall {
                Span::styled("HOLD (D-Miss)", Style::default().fg(Color::Red))
            } else {
                Span::styled("FETCHING", Style::default().fg(Color::Green))
            }),
        ];
        frame.render_widget(
            Paragraph::new(if_lines).block(
                Block::bordered()
                    .title(" IF (Fetch) ")
                    .border_style(Style::default().fg(if_color)),
            ),
            if_a,
        );
        
        let (id_lines, id_color) = match &self.cpu.current.if_id {
            Some(s) => (
                vec![
                    Line::styled(
                        format!("{}", decode(s.raw_inst)),
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                    ),
                    Line::from(format!("PC: {:#06x}", s.pc)),
                    Line::from(format!("Raw: {:#010x}", s.raw_inst)),
                ],
                if self.last_events.load_use_stall { Color::Yellow } else { Color::Green },
            ),
            None => (
                vec![Line::styled("bubble (NOP)", Style::default().fg(Color::DarkGray))],
                Color::DarkGray,
            ),
        };
        frame.render_widget(
            Paragraph::new(id_lines).block(
                Block::bordered()
                    .title(" ID (IF/ID) ")
                    .border_style(Style::default().fg(id_color)),
            ),
            id_a,
        );
        
        let (ex_lines, ex_color) = match &self.cpu.current.id_ex {
            Some(s) => (
                vec![
                    Line::styled(
                        format!("{}", s.inst),
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                    ),
                    Line::from(format!("PC: {:#06x}", s.pc)),
                    Line::from(format!("rs1={} rs2={}", s.rs1_val, s.rs2_val)),
                ],
                if self.last_events.branch_flush { Color::LightRed } else { Color::Green },
            ),
            None => (
                vec![Line::styled("bubble (NOP)", Style::default().fg(Color::DarkGray))],
                Color::DarkGray,
            ),
        };
        frame.render_widget(
            Paragraph::new(ex_lines).block(
                Block::bordered()
                    .title(" EX (ID/EX) ")
                    .border_style(Style::default().fg(ex_color)),
            ),
            ex_a,
        );
        
        let (mem_lines, mem_color) = match &self.cpu.current.ex_mem {
            Some(s) => {
                let req_str = match &s.mem_req {
                    Some(MemReq::Read { addr, .. }) => format!("RD @{:#06x}", addr),
                    Some(MemReq::Write { addr, data, .. }) => format!("WR @{:#06x}={}", addr, data),
                    None => "no-mem".into(),
                };
                (
                    vec![
                        Line::styled(
                            format!("{}", s.inst),
                            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                        ),
                        Line::from(format!("ALU: {} ({:#x})", s.alu_out, s.alu_out)),
                        Line::from(req_str),
                    ],
                    if self.last_events.dcache_stall { Color::Red } else { Color::Green },
                )
            }
            None => (
                vec![Line::styled("bubble (NOP)", Style::default().fg(Color::DarkGray))],
                Color::DarkGray,
            ),
        };
        frame.render_widget(
            Paragraph::new(mem_lines).block(
                Block::bordered()
                    .title(" MEM (EX/MEM) ")
                    .border_style(Style::default().fg(mem_color)),
            ),
            mem_a,
        );
        
        let (wb_lines, wb_color) = match &self.cpu.current.mem_wb {
            Some(s) => (
                vec![
                    Line::styled(
                        format!("{}", s.inst),
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                    ),
                    Line::from(if s.write_reg && s.rd != 0 {
                        format!("x{} <- {}", s.rd, s.result)
                    } else {
                        "sem escrita".into()
                    }),
                    Line::from(format!("PC: {:#06x}", s.pc)),
                ],
                Color::Blue,
            ),
            None => (
                vec![Line::styled("bubble (NOP)", Style::default().fg(Color::DarkGray))],
                Color::DarkGray,
            ),
        };
        frame.render_widget(
            Paragraph::new(wb_lines).block(
                Block::bordered()
                    .title(" WB (MEM/WB) ")
                    .border_style(Style::default().fg(wb_color)),
            ),
            wb_a,
        );
    }

    fn render_registers(&self, frame: &mut Frame, area: Rect) {
        let mut rows = Vec::with_capacity(16);
        for i in 0..16 {
            let r1 = i;
            let r2 = i + 16;
            let (v1, v2) = (self.cpu.regs[r1], self.cpu.regs[r2]);
            let c1 = v1 != self.prev_regs[r1];
            let c2 = v2 != self.prev_regs[r2];

            let style_for = |val: u32, changed: bool| {
                if changed {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else if val != 0 {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::DarkGray)
                }
            };

            rows.push(Row::new(vec![
                Cell::from(format!("x{:02}", r1)).style(Style::default().fg(Color::Cyan)),
                Cell::from(format!("{:<6} {:#06x}", v1, v1)).style(style_for(v1, c1)),
                Cell::from(format!("x{:02}", r2)).style(Style::default().fg(Color::Cyan)),
                Cell::from(format!("{:<6} {:#06x}", v2, v2)).style(style_for(v2, c2)),
            ]));
        }

        let table = Table::new(
            rows,
            [
                Constraint::Length(4),
                Constraint::Min(13),
                Constraint::Length(4),
                Constraint::Min(13),
            ],
        )
            .header(
                Row::new(["Reg", "Val (Dec / Hex)", "Reg", "Val (Dec / Hex)"])
                    .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)),
            )
            .block(Block::bordered().title(" Banco de Registradores "));

        frame.render_widget(table, area);
    }
    
    fn inspector_title(&self, detail: String) -> Line<'static> {
        let tab_span = |tab: InspectorTab, label: &'static str| {
            if self.tab == tab {
                Span::styled(
                    format!(" {} ", label),
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(format!(" {} ", label), Style::default().fg(Color::Gray))
            }
        };

        Line::from(vec![
            Span::raw(" "),
            tab_span(InspectorTab::DCache, "1:D-Cache"),
            Span::raw(" "),
            tab_span(InspectorTab::ICache, "2:I-Cache"),
            Span::raw(" "),
            tab_span(InspectorTab::Disasm, "3:Disasm"),
            Span::raw(" "),
            tab_span(InspectorTab::Ram, "4:RAM"),
            Span::styled(format!("  {} ", detail), Style::default().fg(Color::Yellow)),
        ])
    }

    fn render_inspector(&self, frame: &mut Frame, area: Rect) {
        match self.tab {
            InspectorTab::DCache => self.render_cache(frame, area, &self.cpu.dcache),
            InspectorTab::ICache => self.render_cache(frame, area, &self.cpu.icache),
            InspectorTab::Disasm => self.render_disasm(frame, area),
            InspectorTab::Ram => self.render_ram(frame, area),
        }
    }

    fn render_cache(&self, frame: &mut Frame, area: Rect, cache: &Cache) {
        let (num_sets, ways, line_size) = cache.geometry();
        let pending_txt = match cache.pending_info() {
            Some((addr, rem)) => format!(" | MISS @{:#06x} ({}c)", addr, rem),
            None => String::new(),
        };

        let detail = format!(
            "({}x{}w {}B) H:{} M:{} ({:.1}%) WB:{}{}",
            num_sets,
            ways,
            line_size,
            cache.hits,
            cache.misses,
            cache.hit_rate(),
            cache.writebacks,
            pending_txt
        );

        let lines = cache.inspect();
        let visible_rows = area.height.saturating_sub(4).max(1) as usize;
        let max_scroll = lines.len().saturating_sub(visible_rows);
        let offset = self.cache_scroll.min(max_scroll);

        let rows: Vec<Row> = lines
            .into_iter()
            .skip(offset)
            .take(visible_rows)
            .map(|l| {
                let row_style = if !l.valid {
                    Style::default().fg(Color::DarkGray)
                } else if l.dirty {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default().fg(Color::Cyan)
                };

                let words_str = if l.valid {
                    l.words
                        .iter()
                        .map(|w| format!("{:08x}", w))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    "-".into()
                };

                Row::new(vec![
                    Cell::from(format!("{}", l.set)),
                    Cell::from(format!("{}", l.way)),
                    Cell::from(if l.valid { "1" } else { "0" }),
                    Cell::from(if l.dirty { "D" } else { "." }),
                    Cell::from(if l.valid { format!("{:#x}", l.tag) } else { "-".into() }),
                    Cell::from(if l.valid { format!("{:#06x}", l.block_addr) } else { "-".into() }),
                    Cell::from(format!("{}", l.last_used)),
                    Cell::from(words_str),
                ])
                    .style(row_style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(4),
                Constraint::Length(4),
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(6),
                Constraint::Length(8),
                Constraint::Length(5),
                Constraint::Min(18),
            ],
        )
            .header(
                Row::new(["Set", "Way", "V", "D", "Tag", "Bloco", "LRU", "Palavras (Hex)"])
                    .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)),
            )
            .block(Block::bordered().title(self.inspector_title(detail)));

        frame.render_widget(table, area);
    }

    fn render_disasm(&self, frame: &mut Frame, area: Rect) {
        let total_words = self.cpu.ram.len() / 4;
        let visible_rows = area.height.saturating_sub(4).max(1) as usize;
        let max_scroll = total_words.saturating_sub(visible_rows);

        let base = self.cpu.ram.base_addr();
        let pc_row = (self.cpu.current.pc.wrapping_sub(base) / 4) as usize;
        let offset = if self.disasm_follow_pc {
            pc_row.saturating_sub(2).min(max_scroll)
        } else {
            self.disasm_scroll.min(max_scroll)
        };

        let mut rows = Vec::with_capacity(visible_rows);
        for word_idx in offset..(offset + visible_rows).min(total_words) {
            let addr = base.wrapping_add((word_idx as u32) * 4);
            let raw = self.cpu.ram.read_word(addr);
            let is_pc = addr == self.cpu.current.pc;

            let mut stages = Vec::new();
            if is_pc {
                stages.push("IF");
            }
            if self.cpu.current.if_id.as_ref().is_some_and(|s| s.pc == addr) {
                stages.push("ID");
            }
            if self.cpu.current.id_ex.as_ref().is_some_and(|s| s.pc == addr) {
                stages.push("EX");
            }
            if self.cpu.current.ex_mem.as_ref().is_some_and(|s| s.pc == addr) {
                stages.push("MEM");
            }
            if self.cpu.current.mem_wb.as_ref().is_some_and(|s| s.pc == addr) {
                stages.push("WB");
            }

            let asm_str = if raw == 0 {
                ".word 0x00000000".to_string()
            } else {
                format!("{}", decode(raw))
            };

            let stage_str = if stages.is_empty() {
                String::new()
            } else {
                format!("[{}]", stages.join(","))
            };

            let row_style = if is_pc {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else if !stages.is_empty() {
                Style::default().fg(Color::Green)
            } else if raw == 0 {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::White)
            };

            rows.push(
                Row::new(vec![
                    Cell::from(if is_pc { "►" } else { " " }),
                    Cell::from(format!("{:#06x}", addr)),
                    Cell::from(format!("{:08x}", raw)),
                    Cell::from(asm_str),
                    Cell::from(stage_str).style(Style::default().fg(Color::Cyan)),
                ])
                    .style(row_style),
            );
        }

        let follow_label = if self.disasm_follow_pc {
            "Seguindo PC"
        } else {
            "Scroll livre ([g] seguir PC)"
        };

        let table = Table::new(
            rows,
            [
                Constraint::Length(2),
                Constraint::Length(8),
                Constraint::Length(10),
                Constraint::Min(18),
                Constraint::Length(16),
            ],
        )
            .header(
                Row::new(["", "End.", "Hex", "Instrução RV32I", "Pipeline"])
                    .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)),
            )
            .block(Block::bordered().title(self.inspector_title(follow_label.into())));

        frame.render_widget(table, area);
    }

    fn render_ram(&self, frame: &mut Frame, area: Rect) {
        let bytes = self.cpu.ram.bytes();
        let bytes_per_row = 16usize;
        let total_rows = bytes.len().div_ceil(bytes_per_row);
        let visible_rows = area.height.saturating_sub(4).max(1) as usize;
        let max_scroll = total_rows.saturating_sub(visible_rows);
        let offset = self.ram_scroll.min(max_scroll);

        // Identifica blocos sujos na D-Cache que ainda não foram gravados na RAM
        let (_, _, line_size) = self.cpu.dcache.geometry();
        let dirty_blocks: Vec<u32> = self
            .cpu
            .dcache
            .inspect()
            .into_iter()
            .filter(|l| l.valid && l.dirty)
            .map(|l| l.block_addr)
            .collect();

        let base = self.cpu.ram.base_addr();
        let mut rows = Vec::with_capacity(visible_rows);
        for row_idx in offset..(offset + visible_rows).min(total_rows) {
            let start = row_idx * bytes_per_row;
            let end = (start + bytes_per_row).min(bytes.len());
            let slice = &bytes[start..end];
            let row_addr = base.wrapping_add(start as u32);

            let has_dirty = dirty_blocks.iter().any(|&blk| {
                row_addr < blk + (line_size as u32) && blk < row_addr + (bytes_per_row as u32)
            });
            let has_nonzero = slice.iter().any(|&b| b != 0);

            let mut hex_str = String::with_capacity(50);
            for (i, b) in slice.iter().enumerate() {
                if i > 0 {
                    hex_str.push(' ');
                    if i % 4 == 0 {
                        hex_str.push(' ');
                    }
                }
                hex_str.push_str(&format!("{:02x}", b));
            }

            let words_dec: String = slice
                .chunks_exact(4)
                .map(|c| format!("{}", u32::from_le_bytes(c.try_into().unwrap())))
                .collect::<Vec<_>>()
                .join(", ");

            let row_style = if has_dirty {
                Style::default().fg(Color::Yellow)
            } else if has_nonzero {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            rows.push(
                Row::new(vec![
                    Cell::from(if has_dirty { "*" } else { " " }),
                    Cell::from(format!("{:#06x}", row_addr)),
                    Cell::from(hex_str),
                    Cell::from(words_dec),
                ])
                    .style(row_style),
            );
        }

        let detail = format!("{}B ([g] 0x0000/0x0100 | *=Dirty na D-Cache)", bytes.len());

        let table = Table::new(
            rows,
            [
                Constraint::Length(2),
                Constraint::Length(8),
                Constraint::Length(51),
                Constraint::Min(16),
            ],
        )
            .header(
                Row::new(["", "End.", "Bytes (Hex - 4 palavras LE)", "Words (u32 Dec)"])
                    .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)),
            )
            .block(Block::bordered().title(self.inspector_title(detail)));

        frame.render_widget(table, area);
    }

    fn render_log(&self, frame: &mut Frame, area: Rect) {
        let max_items = area.height.saturating_sub(2) as usize;
        let start = self.history.len().saturating_sub(max_items);

        let items: Vec<ListItem> = self.history[start..]
            .iter()
            .map(|line| {
                let style = if line.contains("D-MISS") || line.contains("I-MISS") {
                    Style::default().fg(Color::LightRed)
                } else if line.contains("LOAD-USE") {
                    Style::default().fg(Color::Yellow)
                } else if line.contains("FLUSH") {
                    Style::default().fg(Color::Magenta)
                } else {
                    Style::default().fg(Color::Gray)
                };
                ListItem::new(Line::styled(line.as_str(), style))
            })
            .collect();

        let list = List::new(items).block(Block::bordered().title(" Trace de Ciclos "));
        frame.render_widget(list, area);
    }

    fn render_footer(&self, frame: &mut Frame, area: Rect) {
        let controls = Line::from(vec![
            Span::styled(" [s/→]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" Step  "),
            Span::styled("[Espaço]", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(" Run  "),
            Span::styled("[1-4/Tab]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" Abas  "),
            Span::styled("[↑↓/PgUpDn]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" Scroll  "),
            Span::styled("[g]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" Ir PC/0x100  "),
            Span::styled("[f]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" Flush  "),
            Span::styled("[r]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" Reset  "),
            Span::styled("[q]", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw(" Sair"),
        ]);

        let footer = Paragraph::new(controls).block(Block::bordered());
        frame.render_widget(footer, area);
    }
}

pub fn launch<F: Fn() -> CarcinusCpu>(factory: F) -> io::Result<()> {
    let mut app = App::new(factory);
    ratatui::run(|terminal| app.run(terminal))
}