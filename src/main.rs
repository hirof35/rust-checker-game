use macroquad::prelude::*;
use macroquad::audio::{load_sound, play_sound, PlaySoundParams, Sound};

#[derive(Clone, Copy, PartialEq)]
enum Difficulty {
    Easy,
    Medium,
    Hard,
}

struct CheckersGame {
    board: [[u8; 8]; 8],
    turn: u8,
    selected: Option<(usize, usize)>,
    must_jump_again: bool,
    last_was_jump: bool,
    history: Vec<([[u8; 8]; 8], u8)>,
    difficulty: Difficulty,
    sound_move: Option<Sound>,
    sound_capture: Option<Sound>,
    ai_delay_start: Option<f64>,
    game_over_msg: Option<String>,
}

impl CheckersGame {
    async fn new() -> Self {
        let sound_move = load_sound("move.wav").await.ok();
        let sound_capture = load_sound("capture.wav").await.ok();

        let mut game = Self {
            board: [[0; 8]; 8],
            turn: 1,
            selected: None,
            must_jump_again: false,
            last_was_jump: false,
            history: Vec::new(),
            difficulty: Difficulty::Medium,
            sound_move,
            sound_capture,
            ai_delay_start: None,
            game_over_msg: None,
        };
        game.reset_game();
        game
    }

    fn reset_game(&mut self) {
        self.board = [[0; 8]; 8];
        for r in 0..8 {
            for c in 0..8 {
                if (r + c) % 2 == 1 {
                    if r < 3 {
                        self.board[r][c] = 2; // 赤(AI)
                    } else if r > 4 {
                        self.board[r][c] = 1; // 黒(Player)
                    }
                }
            }
        }
        self.turn = 1;
        self.selected = None;
        self.must_jump_again = false;
        self.last_was_jump = false;
        self.history.clear();
        self.ai_delay_start = None;
        self.game_over_msg = None;
    }

    fn play_my_sound(&self, is_capture: bool) {
        let sound = if is_capture { &self.sound_capture } else { &self.sound_move };
        if let Some(s) = sound {
            // 【修正】*s から s に変更（参照をそのまま渡す）
            play_sound(s, PlaySoundParams { looped: false, volume: 1.0 });
        }
    }

    fn move_piece_on_board(
        &self,
        b: &mut [[u8; 8]; 8],
        start: (usize, usize),
        end: (usize, usize),
        is_simulation: bool,
        last_was_jump: &mut bool,
    ) -> bool {
        let (r1, c1) = start;
        let (r2, c2) = end;
        let p = b[r1][c1];
        if p == 0 { return false; }

        let dr = r2 as isize - r1 as isize;
        let dc = (c2 as isize - c1 as isize).abs();

        let is_king = p > 10;
        let is_player = p % 10 == 1;

        let normal_dr = if is_player { -1 } else { 1 };
        if dc == 1 && (dr == normal_dr || (is_king && dr.abs() == 1)) {
            if b[r2][c2] == 0 {
                self.execute_raw_move(b, r1, c1, r2, c2);
                if !is_simulation {
                    self.play_my_sound(false);
                }
                *last_was_jump = false;
                return true;
            }
        }

        let jump_dr = if is_player { -2 } else { 2 };
        if dc == 2 && (dr == jump_dr || (is_king && dr.abs() == 2)) {
            let mid_r = ((r1 + r2) / 2) as usize;
            let mid_c = ((c1 + c2) / 2) as usize;
            if b[mid_r][mid_c] != 0 && b[mid_r][mid_c] % 10 != p % 10 {
                if b[r2][c2] == 0 {
                    b[mid_r][mid_c] = 0;
                    self.execute_raw_move(b, r1, c1, r2, c2);
                    if !is_simulation {
                        self.play_my_sound(true);
                    }
                    *last_was_jump = true;
                    return true;
                }
            }
        }

        false
    }

    fn execute_raw_move(&self, b: &mut [[u8; 8]; 8], r1: usize, c1: usize, r2: usize, c2: usize) {
        let p = b[r1][c1];
        b[r1][c1] = 0;
        if (p == 1 && r2 == 0) || (p == 2 && r2 == 7) {
            b[r2][c2] = if p < 10 { p + 10 } else { p };
        } else {
            b[r2][c2] = p;
        }
    }

    fn after_move(&mut self, r: usize, c: usize) {
        if self.last_was_jump && self.can_jump_further(r, c, None) {
            self.selected = Some((r, c));
            self.must_jump_again = true;
            if self.turn == 2 {
                self.ai_delay_start = Some(get_time());
            }
        } else {
            self.selected = None;
            self.must_jump_again = false;
            self.turn = if self.turn == 1 { 2 } else { 1 };
            if !self.check_end() && self.turn == 2 {
                self.ai_delay_start = Some(get_time());
            }
        }
    }

    fn can_jump_further(&self, r: usize, c: usize, b_opt: Option<&[[u8; 8]; 8]>) -> bool {
        let b = b_opt.unwrap_or(&self.board);
        let p = b[r][c];
        if p == 0 { return false; }

        let dirs = if p > 10 {
            vec![-1, 1]
        } else if p % 10 == 1 {
            vec![-1]
        } else {
            vec![1]
        };

        for dr in dirs {
            for dc in [-1, 1] {
                let er = r as isize + 2 * dr;
                let ec = c as isize + 2 * dc;
                if er >= 0 && er < 8 && ec >= 0 && ec < 8 {
                    let er = er as usize;
                    let ec = ec as usize;
                    if b[er][ec] == 0 {
                        let mid_r = (r as isize + dr) as usize;
                        let mid_c = (c as isize + dc) as usize;
                        let mid_p = b[mid_r][mid_c];
                        if mid_p != 0 && mid_p % 10 != p % 10 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn get_all_moves(&self, player: u8, b: &[[u8; 8]; 8]) -> Vec<((usize, usize), (usize, usize), bool)> {
        let mut moves = Vec::new();
        for r in 0..8 {
            for c in 0..8 {
                if b[r][c] % 10 == player {
                    for dr in [-2, -1, 1, 2] {
                        for dc in [-2, -1, 1, 2] {
                            let nr = r as isize + dr;
                            let nc = c as isize + dc;
                            if nr >= 0 && nr < 8 && nc >= 0 && nc < 8 {
                                let nr = nr as usize;
                                let nc = nc as usize;
                                let mut tmp = *b;
                                let mut lwj = false;
                                if self.move_piece_on_board(&mut tmp, (r, c), (nr, nc), true, &mut lwj) {
                                    moves.push(((r, c), (nr, nc), lwj));
                                }
                            }
                        }
                    }
                }
            }
        }
        moves
    }

    fn ai_move(&mut self) {
        let moves = self.get_all_moves(2, &self.board);
        if moves.is_empty() {
            self.check_end();
            return;
        }

        // 【修正】macroquad内蔵のランダム機能（トレイト）を使用
        use macroquad::rand::ChooseRandom;

        let m = match self.difficulty {
            Difficulty::Easy => moves.choose().cloned(), // 引数(&mut rng)が不要に
            Difficulty::Medium => {
                let jumps: Vec<_> = moves.iter().filter(|x| x.2).cloned().collect();
                if !jumps.is_empty() {
                    jumps.choose().cloned()
                } else {
                    moves.choose().cloned()
                }
            }
            Difficulty::Hard => {
                let mut best_s = -999;
                let mut best_ms = Vec::new();
                for (start, end, _) in &moves {
                    let mut tmp = self.board;
                    let mut lwj = false;
                    self.move_piece_on_board(&mut tmp, *start, *end, true, &mut lwj);

                    let mut s = 0;
                    for row in &tmp {
                        for &p in row {
                            if p != 0 {
                                let score = if p == 22 { 20 } else if p % 10 == 2 { 10 } else if p == 11 { -20 } else { -10 };
                                s += score;
                            }
                        }
                    }
                    if s > best_s {
                        best_s = s;
                        best_ms = vec![(*start, *end)];
                    } else if s == best_s {
                        best_ms.push((*start, *end));
                    }
                }
                if let Some(&(start, end)) = best_ms.choose() {
                    let is_j = (start.0 as isize - end.0 as isize).abs() == 2;
                    Some((start, end, is_j))
                } else {
                    None
                }
            }
        };

        if let Some((start, end, _)) = m {
            self.selected = Some(start);
            let mut b = self.board;
            let mut lwj = self.last_was_jump;
            self.move_piece_on_board(&mut b, start, end, false, &mut lwj);
            self.board = b;
            self.last_was_jump = lwj;

            self.after_move(end.0, end.1);
        }
    }

    fn undo(&mut self) {
        if let Some((prev_board, prev_turn)) = self.history.pop() {
            self.board = prev_board;
            self.turn = prev_turn;
            self.selected = None;
            self.must_jump_again = false;
            self.game_over_msg = None;
        }
    }

    fn check_end(&mut self) -> bool {
        let (b_count, r_count) = self.count_pieces();
        if b_count == 0 || r_count == 0 {
            let winner = if r_count == 0 { "Player Wins!" } else { "AI Wins!" };
            self.game_over_msg = Some(winner.to_string());
            true
        } else {
            false
        }
    }

    fn handle_click(&mut self, mx: f32, my: f32) {
        if self.game_over_msg.is_some() {
            if mx >= 490.0 && mx <= 610.0 && my >= 300.0 && my <= 330.0 {
                self.reset_game();
            }
            return;
        }

        if mx < 480.0 && my < 480.0 {
            if self.turn == 2 { return; }
            let c = (mx / 60.0) as usize;
            let r = (my / 60.0) as usize;
            if c < 8 && r < 8 {
                if self.board[r][c] % 10 == 1 && !self.must_jump_again {
                    self.selected = Some((r, c));
                } else if let Some(sel) = self.selected {
                    let prev = (self.board, self.turn);

                    let mut b = self.board;
                    let mut lwj = self.last_was_jump;
                    if self.move_piece_on_board(&mut b, sel, (r, c), false, &mut lwj) {
                        self.board = b;
                        self.last_was_jump = lwj;
                        self.history.push(prev);
                        self.after_move(r, c);
                    }
                }
            }
        } else if mx >= 490.0 && mx <= 610.0 {
            if my >= 40.0 && my <= 60.0 {
                self.difficulty = Difficulty::Easy;
            } else if my >= 65.0 && my <= 85.0 {
                self.difficulty = Difficulty::Medium;
            } else if my >= 90.0 && my <= 110.0 {
                self.difficulty = Difficulty::Hard;
            }

            if my >= 260.0 && my <= 290.0 {
                self.undo();
            }
            if my >= 300.0 && my <= 330.0 {
                self.reset_game();
            }
        }
    }

    fn count_pieces(&self) -> (i32, i32) {
        let mut b = 0;
        let mut r = 0;
        for row in &self.board {
            for &p in row {
                if p == 1 || p == 11 { b += 1; }
                if p == 2 || p == 22 { r += 1; }
            }
        }
        (b, r)
    }

    fn draw(&self) {
        clear_background(WHITE);

        for r in 0..8 {
            for c in 0..8 {
                let x = c as f32 * 60.0;
                let y = r as f32 * 60.0;
                let color = if (r + c) % 2 == 0 {
                    Color::from_rgba(0xDD, 0xBB, 0x99, 0xFF)
                } else {
                    Color::from_rgba(0x66, 0x44, 0x22, 0xFF)
                };
                draw_rectangle(x, y, 60.0, 60.0, color);

                let p = self.board[r][c];
                if p != 0 {
                    let p_color = if p % 10 == 1 { BLACK } else { RED };
                    let outline_color = if self.selected == Some((r, c)) { YELLOW } else { WHITE };

                    draw_circle(x + 30.0, y + 30.0, 22.0, outline_color);
                    draw_circle(x + 30.0, y + 30.0, 20.0, p_color);

                    if p > 10 {
                        draw_text("K", x + 22.0, y + 38.0, 24.0, WHITE);
                    }
                }
            }
        }

        let sb_x = 480.0;
        draw_rectangle(sb_x, 0.0, 150.0, 480.0, LIGHTGRAY);

        draw_text("DIFFICULTY", sb_x + 10.0, 30.0, 18.0, BLACK);

        let levels = [
            (Difficulty::Easy, "Easy", 50.0),
            (Difficulty::Medium, "Medium", 75.0),
            (Difficulty::Hard, "Hard", 100.0),
        ];
        for &(lvl, label, y) in &levels {
            let is_selected = self.difficulty == lvl;
            draw_circle(sb_x + 20.0, y, 6.0, if is_selected { BLUE } else { WHITE });
            draw_circle_lines(sb_x + 20.0, y, 6.0, 1.0, BLACK);
            draw_text(label, sb_x + 35.0, y + 5.0, 16.0, BLACK);
        }

        let (b_count, r_count) = self.count_pieces();
        let score_y = 150.0;
        draw_text(&format!("Black(You): {}", b_count), sb_x + 10.0, score_y, 14.0, BLACK);
        draw_text(&format!("Red(AI): {}", r_count), sb_x + 10.0, score_y + 20.0, 14.0, BLACK);
        
        draw_text("[Captured]", sb_x + 10.0, score_y + 50.0, 14.0, BLACK);
        draw_text(&format!("Player: {}", 12 - r_count), sb_x + 10.0, score_y + 70.0, 14.0, BLACK);
        draw_text(&format!("AI: {}", 12 - b_count), sb_x + 10.0, score_y + 90.0, 14.0, BLACK);

        let btn_undo_y = 260.0;
        draw_rectangle(sb_x + 10.0, btn_undo_y, 130.0, 30.0, DARKGRAY);
        draw_text("Undo", sb_x + 50.0, btn_undo_y + 20.0, 16.0, WHITE);

        let btn_reset_y = 300.0;
        draw_rectangle(sb_x + 10.0, btn_reset_y, 130.0, 30.0, DARKGRAY);
        draw_text("Reset", sb_x + 50.0, btn_reset_y + 20.0, 16.0, WHITE);

        if let Some(ref msg) = self.game_over_msg {
            draw_rectangle(60.0, 180.0, 360.0, 120.0, Color::from_rgba(0, 0, 0, 200));
            draw_text("Game Over", 180.0, 220.0, 24.0, WHITE);
            draw_text(msg, 190.0, 260.0, 20.0, WHITE);
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Rust Checkers".to_owned(),
        window_width: 630,
        window_height: 480,
        window_resizable: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // 【修正】起動ごとにランダムな展開になるよう、現在時刻で乱数をシード化
    macroquad::rand::srand(macroquad::miniquad::date::now() as u64);

    let mut game = CheckersGame::new().await;

    loop {
        if game.turn == 2 && game.game_over_msg.is_none() {
            if let Some(start_time) = game.ai_delay_start {
                if get_time() - start_time >= 0.6 {
                    game.ai_move();
                }
            }
        }

        if is_mouse_button_pressed(MouseButton::Left) {
            let (mx, my) = mouse_position();
            game.handle_click(mx, my);
        }

        game.draw();
        next_frame().await
    }
}