use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::fs;

use crate::char_set::CharSetManager;
use crate::test2::{DriverType, Edge, Graph, LexemeCategory, State, StateType, generate_basic_nfa};
use crate::test3::{e_closure, move_states};

/// 实验三工具产生的错误，保留输入文本中的行列位置。
#[derive(Debug, Clone)]
pub struct RegexToolError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl RegexToolError {
    fn new(message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            message: message.into(),
            line,
            column,
        }
    }
}

impl fmt::Display for RegexToolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "正则工具错误（第{}行，第{}列）：{}",
            self.line, self.column, self.message
        )
    }
}

impl Error for RegexToolError {}

/// 正则规格中的词法单元。
#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Name(String),
    /// 单引号中的字符或字符串。多字符常量按隐式连接处理。
    Literal(Vec<char>),
    At,
    LParen,
    RParen,
    Pipe,
    Tilde,
    Minus,
    Star,
    Plus,
    Question,
    Equals,
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
    column: usize,
}

/// 把规格文本切分为词法单元。
///
/// 引号外空白只用于分隔名称；换行是命名定义的结束标志。
struct SpecLexer {
    chars: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
    line_has_code: bool,
}

impl SpecLexer {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            position: 0,
            line: 1,
            column: 1,
            line_has_code: false,
        }
    }

    fn tokenize(mut self) -> Result<Vec<Token>, RegexToolError> {
        let mut tokens = Vec::new();

        while let Some(input) = self.peek() {
            let line = self.line;
            let column = self.column;

            match input {
                ' ' | '\t' => {
                    self.advance();
                }
                '\r' => {
                    self.advance();
                    if self.peek() == Some('\n') {
                        self.advance();
                    }
                    tokens.push(Token {
                        kind: TokenKind::Newline,
                        line,
                        column,
                    });
                    self.line_has_code = false;
                }
                '\n' => {
                    self.advance();
                    tokens.push(Token {
                        kind: TokenKind::Newline,
                        line,
                        column,
                    });
                    self.line_has_code = false;
                }
                '#' if !self.line_has_code => {
                    while let Some(comment_char) = self.peek() {
                        if comment_char == '\n' || comment_char == '\r' {
                            break;
                        }
                        self.advance();
                    }
                }
                '\'' | '‘' => {
                    let value = self.read_literal(input)?;
                    tokens.push(Token {
                        kind: TokenKind::Literal(value),
                        line,
                        column,
                    });
                    self.line_has_code = true;
                }
                value if value.is_ascii_alphabetic() || value == '_' => {
                    let name = self.read_name();
                    tokens.push(Token {
                        kind: TokenKind::Name(name),
                        line,
                        column,
                    });
                    self.line_has_code = true;
                }
                '@' => {
                    self.advance();
                    tokens.push(Token {
                        kind: TokenKind::At,
                        line,
                        column,
                    });
                    self.line_has_code = true;
                }
                '(' => self.push_single(&mut tokens, TokenKind::LParen, line, column),
                ')' => self.push_single(&mut tokens, TokenKind::RParen, line, column),
                '|' => self.push_single(&mut tokens, TokenKind::Pipe, line, column),
                '~' => self.push_single(&mut tokens, TokenKind::Tilde, line, column),
                '-' => self.push_single(&mut tokens, TokenKind::Minus, line, column),
                '*' => self.push_single(&mut tokens, TokenKind::Star, line, column),
                '+' => self.push_single(&mut tokens, TokenKind::Plus, line, column),
                '?' => self.push_single(&mut tokens, TokenKind::Question, line, column),
                '=' => self.push_single(&mut tokens, TokenKind::Equals, line, column),
                _ => {
                    return Err(RegexToolError::new(
                        format!("无法识别的规格字符 {input:?}"),
                        line,
                        column,
                    ));
                }
            }
        }

        tokens.push(Token {
            kind: TokenKind::Eof,
            line: self.line,
            column: self.column,
        });
        Ok(tokens)
    }

    fn push_single(
        &mut self,
        tokens: &mut Vec<Token>,
        kind: TokenKind,
        line: usize,
        column: usize,
    ) {
        self.advance();
        tokens.push(Token { kind, line, column });
        self.line_has_code = true;
    }

    fn read_name(&mut self) -> String {
        let mut name = String::new();
        while let Some(input) = self.peek() {
            if input.is_ascii_alphanumeric() || input == '_' {
                name.push(input);
                self.advance();
            } else {
                break;
            }
        }
        name
    }

    fn read_literal(&mut self, opening_quote: char) -> Result<Vec<char>, RegexToolError> {
        let start_line = self.line;
        let start_column = self.column;
        self.advance();
        let closing_quote = if opening_quote == '‘' {
            '’'
        } else {
            opening_quote
        };
        let mut result = Vec::new();

        while let Some(input) = self.peek() {
            if input == closing_quote || (opening_quote == '‘' && input == '\'') {
                self.advance();
                return Ok(result);
            }
            if input == '\n' || input == '\r' {
                break;
            }
            if input == '\\' {
                self.advance();
                result.push(self.read_escape(start_line, start_column)?);
            } else {
                result.push(input);
                self.advance();
            }
        }

        Err(RegexToolError::new(
            "字符常量缺少右引号",
            start_line,
            start_column,
        ))
    }

    fn read_escape(
        &mut self,
        start_line: usize,
        start_column: usize,
    ) -> Result<char, RegexToolError> {
        let Some(escaped) = self.advance() else {
            return Err(RegexToolError::new(
                "转义序列不完整",
                start_line,
                start_column,
            ));
        };

        match escaped {
            'r' => Ok('\r'),
            'n' => Ok('\n'),
            't' => Ok('\t'),
            '\\' => Ok('\\'),
            '\'' => Ok('\''),
            '"' => Ok('"'),
            value if value.is_ascii_digit() => {
                let mut code = value.to_digit(10).unwrap();
                while let Some(next) = self.peek() {
                    if let Some(digit) = next.to_digit(10) {
                        code = code * 10 + digit;
                        self.advance();
                    } else {
                        break;
                    }
                }
                char::from_u32(code).ok_or_else(|| {
                    RegexToolError::new(
                        format!("无效的字符编码 \\{code}"),
                        start_line,
                        start_column,
                    )
                })
            }
            other => Ok(other),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let input = self.chars.get(self.position).copied()?;
        self.position += 1;
        if input == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(input)
    }
}

/// 正则表达式的抽象语法树。
#[derive(Debug, Clone)]
enum RegexExpr {
    Name(String),
    Char(char),
    Union(Box<RegexExpr>, Box<RegexExpr>),
    Concat(Vec<RegexExpr>),
    Range(Box<RegexExpr>, Box<RegexExpr>),
    Difference(Box<RegexExpr>, Box<RegexExpr>),
    Repeat(Box<RegexExpr>, RepeatKind),
}

#[derive(Debug, Clone, Copy)]
enum RepeatKind {
    Star,
    Plus,
    Question,
}

#[derive(Debug, Clone)]
struct RegexDefinition {
    name: String,
    category: bool,
    expression: RegexExpr,
    line: usize,
}

/// 递归下降解析器。
///
/// 优先级从低到高依次为：
/// `|` < 隐式连接 < `~`/`-` < `*`/`+`/`?` < 括号和原子。
struct SpecParser {
    tokens: Vec<Token>,
    position: usize,
}

impl SpecParser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn parse(mut self) -> Result<Vec<RegexDefinition>, RegexToolError> {
        let mut definitions = Vec::new();

        while !matches!(self.current().kind, TokenKind::Eof) {
            if self.consume_if(|kind| matches!(kind, TokenKind::Newline)) {
                continue;
            }

            let line = self.current().line;
            let category = self.consume_if(|kind| matches!(kind, TokenKind::At));
            let name = match &self.current().kind {
                TokenKind::Name(name) => name.clone(),
                _ => return Err(self.error_here("命名定义必须以名称开始")),
            };
            self.advance();

            // 指导书中的赋值号在部分字体下可能显示不清；
            // 本工具把 `=` 作为可省略的分隔符，因此两种写法都接受。
            self.consume_if(|kind| matches!(kind, TokenKind::Equals));
            let expression = self.parse_union()?;
            definitions.push(RegexDefinition {
                name,
                category,
                expression,
                line,
            });

            match self.current().kind {
                TokenKind::Newline => {
                    self.advance();
                }
                TokenKind::Eof => {}
                _ => return Err(self.error_here("定义结束后只能换行或文件结束")),
            }
        }

        if definitions.is_empty() {
            return Err(RegexToolError::new("规格文件中没有命名定义", 1, 1));
        }
        Ok(definitions)
    }

    fn parse_union(&mut self) -> Result<RegexExpr, RegexToolError> {
        let mut expression = self.parse_concat()?;
        while self.consume_if(|kind| matches!(kind, TokenKind::Pipe)) {
            let right = self.parse_concat()?;
            expression = RegexExpr::Union(Box::new(expression), Box::new(right));
        }
        Ok(expression)
    }

    fn parse_concat(&mut self) -> Result<RegexExpr, RegexToolError> {
        let mut items = Vec::new();
        while self.starts_atom() {
            items.push(self.parse_range()?);
        }

        match items.len() {
            0 => Err(self.error_here("缺少正则表达式")),
            1 => Ok(items.pop().unwrap()),
            _ => Ok(RegexExpr::Concat(items)),
        }
    }

    fn parse_range(&mut self) -> Result<RegexExpr, RegexToolError> {
        let mut expression = self.parse_postfix()?;
        loop {
            if self.consume_if(|kind| matches!(kind, TokenKind::Tilde)) {
                let right = self.parse_postfix()?;
                expression = RegexExpr::Range(Box::new(expression), Box::new(right));
            } else if self.consume_if(|kind| matches!(kind, TokenKind::Minus)) {
                let right = self.parse_postfix()?;
                expression = RegexExpr::Difference(Box::new(expression), Box::new(right));
            } else {
                break;
            }
        }
        Ok(expression)
    }

    fn parse_postfix(&mut self) -> Result<RegexExpr, RegexToolError> {
        let mut expression = self.parse_atom()?;
        loop {
            let repeat = if self.consume_if(|kind| matches!(kind, TokenKind::Star)) {
                Some(RepeatKind::Star)
            } else if self.consume_if(|kind| matches!(kind, TokenKind::Plus)) {
                Some(RepeatKind::Plus)
            } else if self.consume_if(|kind| matches!(kind, TokenKind::Question)) {
                Some(RepeatKind::Question)
            } else {
                None
            };

            let Some(repeat) = repeat else {
                break;
            };
            expression = RegexExpr::Repeat(Box::new(expression), repeat);
        }
        Ok(expression)
    }

    fn parse_atom(&mut self) -> Result<RegexExpr, RegexToolError> {
        match self.current().kind.clone() {
            TokenKind::Name(name) => {
                self.advance();
                Ok(RegexExpr::Name(name))
            }
            TokenKind::Literal(value) => {
                self.advance();
                if value.is_empty() {
                    return Err(self.error_here("字符常量不能为空"));
                }
                if value.len() == 1 {
                    Ok(RegexExpr::Char(value[0]))
                } else {
                    Ok(RegexExpr::Concat(
                        value.into_iter().map(RegexExpr::Char).collect(),
                    ))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expression = self.parse_union()?;
                if !self.consume_if(|kind| matches!(kind, TokenKind::RParen)) {
                    return Err(self.error_here("缺少右括号"));
                }
                Ok(expression)
            }
            _ => Err(self.error_here("此处需要一个名称、字符常量或左括号")),
        }
    }

    fn starts_atom(&self) -> bool {
        matches!(
            self.current().kind,
            TokenKind::Name(_) | TokenKind::Literal(_) | TokenKind::LParen
        )
    }

    fn consume_if(&mut self, predicate: impl FnOnce(&TokenKind) -> bool) -> bool {
        if predicate(&self.current().kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn advance(&mut self) {
        if self.position + 1 < self.tokens.len() {
            self.position += 1;
        }
    }

    fn error_here(&self, message: impl Into<String>) -> RegexToolError {
        RegexToolError::new(message, self.current().line, self.current().column)
    }
}

/// 单字符集合，保存为互不重叠、按起点排序的闭区间。
#[derive(Debug, Clone, PartialEq, Eq)]
struct CharRangeSet {
    ranges: Vec<(char, char)>,
}

impl CharRangeSet {
    fn from_char(value: char) -> Self {
        Self {
            ranges: vec![(value, value)],
        }
    }

    fn from_range(start: char, end: char) -> Self {
        Self {
            ranges: vec![(start, end)],
        }
    }

    /// 合并两个字符集，并合并相邻或重叠的区间。
    fn union(self, other: Self) -> Self {
        let mut ranges = self.ranges;
        ranges.extend(other.ranges);
        ranges.sort_unstable();

        let mut merged: Vec<(char, char)> = Vec::new();
        for (start, end) in ranges {
            if let Some((_, previous_end)) = merged.last_mut() {
                let can_merge = (*previous_end as u32)
                    .checked_add(1)
                    .is_some_and(|next| start as u32 <= next);
                if can_merge {
                    if end > *previous_end {
                        *previous_end = end;
                    }
                    continue;
                }
            }
            merged.push((start, end));
        }
        Self { ranges: merged }
    }

    /// 从当前字符集中删除另一个字符集覆盖的所有字符。
    fn difference(&self, excluded: &Self) -> Self {
        let mut result = Vec::new();

        for (start, end) in self.ranges.iter().copied() {
            let mut pieces = vec![(start, end)];
            for (remove_start, remove_end) in excluded.ranges.iter().copied() {
                let mut next_pieces = Vec::new();
                for (piece_start, piece_end) in pieces {
                    if remove_end < piece_start || remove_start > piece_end {
                        next_pieces.push((piece_start, piece_end));
                        continue;
                    }
                    if piece_start < remove_start {
                        if let Some(before) = previous_char(remove_start) {
                            next_pieces.push((piece_start, before));
                        }
                    }
                    if remove_end < piece_end {
                        if let Some(after) = next_char(remove_end) {
                            next_pieces.push((after, piece_end));
                        }
                    }
                }
                pieces = next_pieces;
            }
            result.extend(pieces);
        }

        Self { ranges: result }
    }

    fn single_char(&self) -> Option<char> {
        match self.ranges.as_slice() {
            [(start, end)] if start == end => Some(*start),
            _ => None,
        }
    }
}

fn next_char(value: char) -> Option<char> {
    char::from_u32(value as u32 + 1)
}

fn previous_char(value: char) -> Option<char> {
    char::from_u32(value as u32 - 1)
}

/// 带类别标记的 Thompson NFA。
///
/// `accept_tags` 与 NFA 图分开保存，因此可以通过并、连接、闭包等运算
/// 继续传播 `@name` 定义的词类，同时不必修改通用 Graph 数据结构。
#[derive(Debug, Clone)]
struct TaggedNfa {
    graph: Graph,
    accept_tags: BTreeMap<i32, BTreeSet<String>>,
}

impl TaggedNfa {
    fn basic_char_set(char_set_id: i32, graph_id: i32) -> Self {
        Self {
            graph: generate_basic_nfa(DriverType::CharSet, char_set_id, graph_id),
            accept_tags: BTreeMap::new(),
        }
    }

    /// 把一条命名定义对应的类别写到所有接受状态上。
    fn categorize(&mut self, category: &str) {
        for state in &self.graph.state_table {
            if state.state_type == StateType::Match {
                self.accept_tags
                    .entry(state.state_id)
                    .or_default()
                    .insert(category.to_string());
            }
        }
    }

    /// 并运算保留两个分支自己的接受状态和类别。
    fn union(self, other: Self, graph_id: i32) -> Self {
        let left_offset = 1;
        let right_offset = 1 + self.graph.num_of_states;
        let mut state_table = vec![State {
            state_id: 0,
            state_type: StateType::Unmatch,
            category: LexemeCategory::None,
        }];
        let mut edge_table = vec![
            Edge {
                from_state: 0,
                next_state: left_offset,
                driver_id: 0,
                driver_type: DriverType::Null,
            },
            Edge {
                from_state: 0,
                next_state: right_offset,
                driver_id: 0,
                driver_type: DriverType::Null,
            },
        ];

        copy_graph(
            &self.graph,
            left_offset,
            false,
            &mut state_table,
            &mut edge_table,
        );
        copy_graph(
            &other.graph,
            right_offset,
            false,
            &mut state_table,
            &mut edge_table,
        );

        let mut accept_tags = BTreeMap::new();
        shift_tags(&mut accept_tags, &self.accept_tags, left_offset);
        shift_tags(&mut accept_tags, &other.accept_tags, right_offset);

        Self {
            graph: Graph {
                graph_id,
                num_of_states: 1 + self.graph.num_of_states + other.graph.num_of_states,
                edge_table,
                state_table,
            },
            accept_tags,
        }
    }

    /// 连接运算只在第二个 NFA 的接受状态结束。
    /// 第一个 NFA 的结束状态改为普通状态，并加空边连接到第二个起点。
    fn concat(self, other: Self, graph_id: i32) -> Self {
        let right_offset = self.graph.num_of_states;
        let mut state_table = Vec::new();
        let mut edge_table = Vec::new();

        copy_graph(&self.graph, 0, true, &mut state_table, &mut edge_table);
        for state in &self.graph.state_table {
            if state.state_type == StateType::Match {
                edge_table.push(Edge {
                    from_state: state.state_id,
                    next_state: right_offset,
                    driver_id: 0,
                    driver_type: DriverType::Null,
                });
            }
        }
        copy_graph(
            &other.graph,
            right_offset,
            false,
            &mut state_table,
            &mut edge_table,
        );

        let mut accept_tags = BTreeMap::new();
        shift_tags(&mut accept_tags, &other.accept_tags, right_offset);

        Self {
            graph: Graph {
                graph_id,
                num_of_states: self.graph.num_of_states + other.graph.num_of_states,
                edge_table,
                state_table,
            },
            accept_tags,
        }
    }

    /// `*`、`+`、`?` 共用的 Thompson 构造。
    fn repeat(self, kind: RepeatKind, graph_id: i32) -> Self {
        let old_start = 1;
        let new_end = self.graph.num_of_states + 1;
        let mut state_table = vec![
            State {
                state_id: 0,
                state_type: StateType::Unmatch,
                category: LexemeCategory::None,
            },
            State {
                state_id: new_end,
                state_type: StateType::Match,
                category: LexemeCategory::None,
            },
        ];
        let mut edge_table = vec![Edge {
            from_state: 0,
            next_state: old_start,
            driver_id: 0,
            driver_type: DriverType::Null,
        }];

        copy_graph(
            &self.graph,
            old_start,
            true,
            &mut state_table,
            &mut edge_table,
        );

        if matches!(kind, RepeatKind::Star | RepeatKind::Question) {
            edge_table.push(Edge {
                from_state: 0,
                next_state: new_end,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }

        for state in &self.graph.state_table {
            if state.state_type != StateType::Match {
                continue;
            }
            let shifted = state.state_id + old_start;
            if matches!(kind, RepeatKind::Star | RepeatKind::Plus) {
                edge_table.push(Edge {
                    from_state: shifted,
                    next_state: old_start,
                    driver_id: 0,
                    driver_type: DriverType::Null,
                });
            }
            edge_table.push(Edge {
                from_state: shifted,
                next_state: new_end,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }

        Self {
            graph: Graph {
                graph_id,
                num_of_states: self.graph.num_of_states + 2,
                edge_table,
                state_table,
            },
            accept_tags: BTreeMap::new(),
        }
    }
}

/// 复制 NFA 的状态和边，并整体平移状态编号。
///
/// `downgrade_accepting` 为真时把原来的 MATCH 状态改成 UNMATCH，
/// 用于连接和闭包运算中的第一个子 NFA。
fn copy_graph(
    source: &Graph,
    offset: i32,
    downgrade_accepting: bool,
    target_states: &mut Vec<State>,
    target_edges: &mut Vec<Edge>,
) {
    for state in &source.state_table {
        target_states.push(State {
            state_id: state.state_id + offset,
            state_type: if downgrade_accepting && state.state_type == StateType::Match {
                StateType::Unmatch
            } else {
                state.state_type
            },
            category: LexemeCategory::None,
        });
    }
    for edge in &source.edge_table {
        target_edges.push(Edge {
            from_state: edge.from_state + offset,
            next_state: edge.next_state + offset,
            driver_id: edge.driver_id,
            driver_type: edge.driver_type,
        });
    }
}

fn shift_tags(
    target: &mut BTreeMap<i32, BTreeSet<String>>,
    source: &BTreeMap<i32, BTreeSet<String>>,
    offset: i32,
) {
    for (state_id, tags) in source {
        target
            .entry(state_id + offset)
            .or_default()
            .extend(tags.iter().cloned());
    }
}

/// 正则表达式求值得到的中间值。
#[derive(Debug, Clone)]
enum RegexValue {
    CharSet(CharRangeSet),
    Nfa(TaggedNfa),
}

/// 编译后的 DFA，以及 DFA 接受状态对应的词类集合。
#[derive(Debug, Clone)]
pub struct TaggedDfa {
    pub graph: Graph,
    pub state_categories: BTreeMap<i32, BTreeSet<String>>,
}

/// 实验三工具的编译结果。
#[derive(Debug, Clone)]
pub struct CompiledRegexTool {
    pub dfa: TaggedDfa,
    pub category_order: Vec<String>,
    pub definition_count: usize,
    pub last_definition: String,
}

/// 编译命名正则规格，并返回最后一条定义对应的 DFA。
pub fn compile_spec(source: &str) -> Result<CompiledRegexTool, RegexToolError> {
    let tokens = SpecLexer::new(source).tokenize()?;
    let definitions = SpecParser::new(tokens).parse()?;
    let mut compiler = RegexCompiler::new();
    let mut last_value = None;
    let mut last_definition = String::new();

    for definition in &definitions {
        let value = compiler
            .evaluate(&definition.expression)
            .map_err(|message| RegexToolError::new(message, definition.line, 1))?;
        let value = if definition.category {
            let mut nfa = compiler
                .to_nfa(value)
                .map_err(|message| RegexToolError::new(message, definition.line, 1))?;
            nfa.categorize(&definition.name);
            if !compiler.category_order.contains(&definition.name) {
                compiler.category_order.push(definition.name.clone());
            }
            RegexValue::Nfa(nfa)
        } else {
            value
        };

        if compiler.definitions.contains_key(&definition.name) {
            return Err(RegexToolError::new(
                format!("命名定义 {} 重复", definition.name),
                definition.line,
                1,
            ));
        }
        compiler
            .definitions
            .insert(definition.name.clone(), value.clone());
        last_value = Some(value);
        last_definition = definition.name.clone();
    }

    let last_value = last_value.expect("the parser rejects empty specification files");
    let nfa = compiler
        .to_nfa(last_value)
        .map_err(|message| RegexToolError::new(message, definitions.len(), 1))?;
    let dfa = tagged_nfa_to_dfa(&nfa, &compiler.char_sets, compiler.next_graph_id);

    Ok(CompiledRegexTool {
        dfa,
        category_order: compiler.category_order,
        definition_count: definitions.len(),
        last_definition,
    })
}

struct RegexCompiler {
    char_sets: CharSetManager,
    definitions: BTreeMap<String, RegexValue>,
    category_order: Vec<String>,
    next_graph_id: i32,
}

impl RegexCompiler {
    fn new() -> Self {
        Self {
            char_sets: CharSetManager::new(),
            definitions: BTreeMap::new(),
            category_order: Vec::new(),
            next_graph_id: 1,
        }
    }

    fn evaluate(&mut self, expression: &RegexExpr) -> Result<RegexValue, String> {
        match expression {
            RegexExpr::Name(name) => self
                .definitions
                .get(name)
                .cloned()
                .ok_or_else(|| format!("名称 {name} 尚未定义或不可引用")),
            RegexExpr::Char(value) => Ok(RegexValue::CharSet(CharRangeSet::from_char(*value))),
            RegexExpr::Union(left, right) => {
                let left = self.evaluate(left)?;
                let right = self.evaluate(right)?;
                self.union_values(left, right)
            }
            RegexExpr::Concat(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.evaluate(item)?);
                }
                self.concat_values(values)
            }
            RegexExpr::Range(left, right) => {
                let left_value = self.evaluate(left)?;
                let left = self.expect_char_set(left_value)?;
                let right_value = self.evaluate(right)?;
                let right = self.expect_char_set(right_value)?;
                let start = left
                    .single_char()
                    .ok_or_else(|| "范围运算左操作数必须是单个字符".to_string())?;
                let end = right
                    .single_char()
                    .ok_or_else(|| "范围运算右操作数必须是单个字符".to_string())?;
                if start > end {
                    return Err(format!("字符范围起点 {start:?} 大于终点 {end:?}"));
                }
                Ok(RegexValue::CharSet(CharRangeSet::from_range(start, end)))
            }
            RegexExpr::Difference(left, right) => {
                let left_value = self.evaluate(left)?;
                let left = self.expect_char_set(left_value)?;
                let right_value = self.evaluate(right)?;
                let right = self.expect_char_set(right_value)?;
                let result = left.difference(&right);
                if result.ranges.is_empty() {
                    return Err("字符集差运算结果为空".to_string());
                }
                Ok(RegexValue::CharSet(result))
            }
            RegexExpr::Repeat(inner, kind) => {
                let inner = self.evaluate(inner)?;
                let nfa = self.to_nfa(inner)?;
                let graph_id = self.take_graph_id();
                Ok(RegexValue::Nfa(nfa.repeat(*kind, graph_id)))
            }
        }
    }

    fn union_values(&mut self, left: RegexValue, right: RegexValue) -> Result<RegexValue, String> {
        match (left, right) {
            (RegexValue::CharSet(left), RegexValue::CharSet(right)) => {
                Ok(RegexValue::CharSet(left.union(right)))
            }
            (left, right) => {
                let left = self.to_nfa(left)?;
                let right = self.to_nfa(right)?;
                let graph_id = self.take_graph_id();
                Ok(RegexValue::Nfa(left.union(right, graph_id)))
            }
        }
    }

    fn concat_values(&mut self, values: Vec<RegexValue>) -> Result<RegexValue, String> {
        if values.is_empty() {
            return Err("连接运算没有操作数".to_string());
        }

        let mut values = values.into_iter();
        let first = values.next().unwrap();
        let mut result = self.to_nfa(first)?;
        for value in values {
            let next = self.to_nfa(value)?;
            let graph_id = self.take_graph_id();
            result = result.concat(next, graph_id);
        }
        Ok(RegexValue::Nfa(result))
    }

    fn expect_char_set(&self, value: RegexValue) -> Result<CharRangeSet, String> {
        match value {
            RegexValue::CharSet(value) => Ok(value),
            RegexValue::Nfa(_) => Err("字符集运算只能作用于单个字符或字符集合".to_string()),
        }
    }

    /// 将单字符集合或已有 NFA 统一转换为 NFA。
    fn to_nfa(&mut self, value: RegexValue) -> Result<TaggedNfa, String> {
        match value {
            RegexValue::Nfa(nfa) => Ok(nfa),
            RegexValue::CharSet(char_set) => {
                let set_id = self.char_sets.add_ranges(&char_set.ranges);
                let graph_id = self.take_graph_id();
                Ok(TaggedNfa::basic_char_set(set_id, graph_id))
            }
        }
    }

    fn take_graph_id(&mut self) -> i32 {
        let graph_id = self.next_graph_id;
        self.next_graph_id += 1;
        graph_id
    }
}

/// 把字符集边展开为具体字符边，供 DFA 子集构造使用。
fn expand_char_set_edges(nfa: &Graph, char_sets: &CharSetManager) -> Graph {
    let mut edge_table = Vec::new();
    for edge in &nfa.edge_table {
        if edge.driver_type != DriverType::CharSet {
            edge_table.push(edge.clone());
            continue;
        }

        for segment in char_sets
            .p_char_set_table
            .iter()
            .filter(|segment| segment.index_id == edge.driver_id)
        {
            for input in segment.from_char..=segment.to_char {
                edge_table.push(Edge {
                    from_state: edge.from_state,
                    next_state: edge.next_state,
                    driver_id: input as i32,
                    driver_type: DriverType::Char,
                });
            }
        }
    }

    Graph {
        graph_id: nfa.graph_id,
        num_of_states: nfa.num_of_states,
        edge_table,
        state_table: nfa.state_table.clone(),
    }
}

/// 带类别传播的 NFA 子集构造。
fn tagged_nfa_to_dfa(nfa: &TaggedNfa, char_sets: &CharSetManager, graph_id: i32) -> TaggedDfa {
    let expanded = expand_char_set_edges(&nfa.graph, char_sets);
    let alphabet: BTreeSet<i32> = expanded
        .edge_table
        .iter()
        .filter(|edge| edge.driver_type == DriverType::Char)
        .map(|edge| edge.driver_id)
        .collect();

    let initial_set = e_closure(&HashSet::from([0]), &expanded);
    let mut state_map = BTreeMap::from([(sorted_set(&initial_set), 0)]);
    let mut pending = VecDeque::from([sorted_set(&initial_set)]);
    let mut state_table = Vec::new();
    let mut edge_table = Vec::new();
    let mut state_categories = BTreeMap::new();
    let mut next_state_id = 0;

    while let Some(current_key) = pending.pop_front() {
        let current_state_id = *state_map.get(&current_key).unwrap();
        let current_set: HashSet<i32> = current_key.iter().copied().collect();

        let mut tags = BTreeSet::new();
        for state_id in &current_set {
            if let Some(accepted_tags) = nfa.accept_tags.get(state_id) {
                tags.extend(accepted_tags.iter().cloned());
            }
        }
        let is_match = current_set.iter().any(|state_id| {
            expanded
                .state_table
                .iter()
                .any(|state| state.state_id == *state_id && state.state_type == StateType::Match)
        });
        if !tags.is_empty() {
            state_categories.insert(current_state_id, tags);
        }
        state_table.push(State {
            state_id: current_state_id,
            state_type: if is_match {
                StateType::Match
            } else {
                StateType::Unmatch
            },
            category: LexemeCategory::None,
        });

        for input in &alphabet {
            let moved = move_states(&current_set, *input, DriverType::Char, &expanded);
            if moved.is_empty() {
                continue;
            }
            let next_set = e_closure(&moved, &expanded);
            let next_key = sorted_set(&next_set);
            let next_state_id = if let Some(existing) = state_map.get(&next_key) {
                *existing
            } else {
                next_state_id += 1;
                state_map.insert(next_key.clone(), next_state_id);
                pending.push_back(next_key);
                next_state_id
            };
            edge_table.push(Edge {
                from_state: current_state_id,
                next_state: next_state_id,
                driver_id: *input,
                driver_type: DriverType::Char,
            });
        }
    }

    TaggedDfa {
        graph: Graph {
            graph_id,
            num_of_states: state_table.len() as i32,
            edge_table,
            state_table,
        },
        state_categories,
    }
}

fn sorted_set(states: &HashSet<i32>) -> Vec<i32> {
    let mut states: Vec<i32> = states.iter().copied().collect();
    states.sort_unstable();
    states
}

/// 词法分析后得到的一个词法单元。
#[derive(Debug, Clone)]
pub struct GeneratedToken {
    pub category: String,
    pub lexeme: String,
    pub line: usize,
    pub column: usize,
}

impl CompiledRegexTool {
    /// 使用生成的目标语言 DFA 扫描源程序。
    ///
    /// 类别优先级按照 `@name` 在规格中出现的顺序确定；
    /// 同一长度下先定义的类别优先，因此 keyword 会覆盖 id。
    pub fn scan(&self, source: &str) -> Result<Vec<GeneratedToken>, RegexToolError> {
        let input: Vec<char> = source.chars().collect();
        let mut position = 0;
        let mut tokens = Vec::new();

        while position < input.len() {
            let start = position;
            let mut state_id = 0;
            let mut last_accept: Option<(usize, String)> = None;

            while position < input.len() {
                let Some(edge) = self.dfa.graph.edge_table.iter().find(|edge| {
                    edge.from_state == state_id
                        && edge.driver_type == DriverType::Char
                        && edge.driver_id == input[position] as i32
                }) else {
                    break;
                };
                state_id = edge.next_state;
                position += 1;

                if let Some(tags) = self.dfa.state_categories.get(&state_id) {
                    let category = self.pick_category(tags).ok_or_else(|| {
                        RegexToolError::new(
                            "DFA 接受到一个未分类状态",
                            source_position(&input, position).0,
                            source_position(&input, position).1,
                        )
                    })?;
                    last_accept = Some((position, category));
                }
            }

            let Some((end, category)) = last_accept else {
                let (line, column) = source_position(&input, start);
                return Err(RegexToolError::new(
                    format!("无法识别字符 {:?}", input[start]),
                    line,
                    column,
                ));
            };

            let lexeme: String = input[start..end].iter().collect();
            position = end;

            // space 和 comment 参与最长匹配，但不进入语法分析阶段。
            if category == "space" || category == "comment" {
                continue;
            }

            let (line, column) = source_position(&input, start);
            tokens.push(GeneratedToken {
                category: category.to_ascii_uppercase(),
                lexeme,
                line,
                column,
            });
        }

        Ok(tokens)
    }

    fn pick_category(&self, tags: &BTreeSet<String>) -> Option<String> {
        self.category_order
            .iter()
            .find(|category| tags.contains(*category))
            .cloned()
            .or_else(|| tags.iter().next().cloned())
    }

    /// 打印 DFA 状态和合并后的字符区间转移。
    pub fn print_dfa(&self) {
        println!(
            "最后一条定义：{}，DFA 状态数：{}",
            self.last_definition, self.dfa.graph.num_of_states
        );
        for state_id in 0..self.dfa.graph.num_of_states {
            let tags = self
                .dfa
                .state_categories
                .get(&state_id)
                .map(|tags| tags.iter().cloned().collect::<Vec<_>>().join(","))
                .unwrap_or_else(|| "NONE".to_string());
            println!("状态 {state_id} [{tags}]");

            let mut transitions: Vec<(char, i32)> = self
                .dfa
                .graph
                .edge_table
                .iter()
                .filter(|edge| edge.from_state == state_id && edge.driver_type == DriverType::Char)
                .filter_map(|edge| {
                    char::from_u32(edge.driver_id as u32).map(|value| (value, edge.next_state))
                })
                .collect();
            transitions.sort_unstable_by_key(|(input, _)| *input);

            let mut index = 0;
            while index < transitions.len() {
                let start = transitions[index].0;
                let target = transitions[index].1;
                let mut end = start;
                while index + 1 < transitions.len()
                    && transitions[index + 1].1 == target
                    && transitions[index + 1].0 as u32 == end as u32 + 1
                {
                    index += 1;
                    end = transitions[index].0;
                }
                if start == end {
                    println!("  {} -> {target}", display_char(start));
                } else {
                    println!(
                        "  {}-{} -> {target}",
                        display_char(start),
                        display_char(end)
                    );
                }
                index += 1;
            }
        }
    }
}

fn source_position(input: &[char], position: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    for input_char in &input[..position] {
        if *input_char == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

fn display_char(input: char) -> String {
    match input {
        ' ' => "SPACE".to_string(),
        '\t' => "\\t".to_string(),
        '\r' => "\\r".to_string(),
        '\n' => "\\n".to_string(),
        '\0' => "\\0".to_string(),
        value if value.is_control() => format!("\\x{:02X}", value as u32),
        value => value.to_string(),
    }
}

/// `cargo run -- regex-tool [规格文件] [源程序]`
pub fn run_cli(spec_path: Option<&str>, source_path: Option<&str>) -> Result<(), Box<dyn Error>> {
    let spec_path = spec_path.unwrap_or("tiny.regex");
    let source_path = source_path.unwrap_or("sample.tny");
    let spec = fs::read_to_string(spec_path)?;
    let source = fs::read_to_string(source_path)?;

    let tool = compile_spec(&spec)?;
    let tokens = tool.scan(&source)?;

    println!(
        "已编译 {} 条命名表达式，目标 DFA 共 {} 个状态。",
        tool.definition_count, tool.dfa.graph.num_of_states
    );
    tool.print_dfa();

    println!();
    println!("{} 的词法单元：", source_path);
    println!("{:>4} {:<6} {:<12} {}", "行", "列", "类别", "单词");
    for token in tokens {
        println!(
            "{:>4} {:<6} {:<12} {}",
            token.line, token.column, token.category, token.lexeme
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compile_tiny_tool() -> CompiledRegexTool {
        compile_spec(include_str!("../tiny.regex")).expect("tiny.regex should compile")
    }

    #[test]
    fn compiles_tiny_regex_specification() {
        let tool = compile_tiny_tool();

        assert_eq!(tool.definition_count, 14);
        assert_eq!(tool.last_definition, "lexeme");
        assert!(tool.dfa.graph.num_of_states > 20);
        assert!(tool.category_order.contains(&"keyword".to_string()));
        assert!(tool.category_order.contains(&"id".to_string()));
    }

    #[test]
    fn generated_lexer_tokenizes_sample_program() {
        let tool = compile_tiny_tool();
        let tokens = tool
            .scan(include_str!("../sample.tny"))
            .expect("sample.tny should tokenize");
        let actual: Vec<(&str, &str)> = tokens
            .iter()
            .map(|token| (token.category.as_str(), token.lexeme.as_str()))
            .collect();
        let expected = vec![
            ("KEYWORD", "read"),
            ("ID", "x"),
            ("DELIMITER", ";"),
            ("KEYWORD", "if"),
            ("NUMBER", "0"),
            ("RELOP", "<"),
            ("ID", "x"),
            ("KEYWORD", "then"),
            ("ID", "fact"),
            ("ASSIGN", ":="),
            ("NUMBER", "1"),
            ("DELIMITER", ";"),
            ("KEYWORD", "repeat"),
            ("ID", "fact"),
            ("ASSIGN", ":="),
            ("ID", "fact"),
            ("MULOP", "*"),
            ("ID", "x"),
            ("DELIMITER", ";"),
            ("ID", "x"),
            ("ASSIGN", ":="),
            ("ID", "x"),
            ("ADDOP", "-"),
            ("NUMBER", "1"),
            ("KEYWORD", "until"),
            ("ID", "x"),
            ("RELOP", "="),
            ("NUMBER", "0"),
            ("DELIMITER", ";"),
            ("KEYWORD", "write"),
            ("ID", "fact"),
            ("KEYWORD", "end"),
        ];

        assert_eq!(actual, expected);
    }

    #[test]
    fn keyword_priority_beats_identifier_for_same_lexeme() {
        let tool = compile_tiny_tool();
        let tokens = tool.scan("if iff").expect("source should tokenize");

        assert_eq!(tokens[0].category, "KEYWORD");
        assert_eq!(tokens[1].category, "ID");
    }

    #[test]
    fn comments_and_whitespace_are_filtered() {
        let tool = compile_tiny_tool();
        let tokens = tool
            .scan("{ a complete comment }\n\t ")
            .expect("comment and spaces should tokenize");

        assert!(tokens.is_empty());
    }

    #[test]
    fn invalid_character_reports_source_position() {
        let tool = compile_tiny_tool();
        let error = tool.scan("@").expect_err("@ is not part of TINY");

        assert_eq!(error.line, 1);
        assert_eq!(error.column, 1);
    }

    #[test]
    fn undefined_name_is_rejected() {
        let error = compile_spec("lexeme = missing\n").expect_err("missing is undefined");

        assert!(error.message.contains("尚未定义"));
    }
}
