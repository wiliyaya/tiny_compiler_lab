//! TINY语言词法分析器。
//!
//! 本模块只实现实验一要求的“词法”部分，不分析TINY程序的语法，
//! 也不生成中间代码。整体流程是：
//!
//! 1. 用test1中的字符集函数描述TINY的词法规则；
//! 2. 用test2中的NFA组合函数为每条词法规则构造NFA；
//! 3. 保留每条规则的接受状态，并把它们合并成一个大的词法NFA；
//! 4. 用test3中的子集构造函数把NFA转换成DFA；
//! 5. 用得到的DFA扫描sample.tny，输出词法单元序列。

use std::error::Error;
use std::fmt;
use std::fs;

use crate::char_set::CharSetManager;
use crate::test2::{
    DriverType, Edge, Graph, LexemeCategory, State, StateType, closure, generate_basic_nfa,
    plus_closure, product, union_nfa,
};
use crate::test3::nfa_to_dfa;

/// 扫描源程序后得到的一个词法单元。
#[derive(Debug, Clone)]
pub struct Token {
    pub category: LexemeCategory,
    pub lexeme: String,
    pub line: usize,
    pub column: usize,
}

/// 词法错误。TINY的字符集是ASCII，因此遇到DFA无法识别的字符就报错。
#[derive(Debug)]
pub struct LexError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for LexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "词法错误（第{}行，第{}列）：{}",
            self.line, self.column, self.message
        )
    }
}

impl Error for LexError {}

/// TINY词法分析器由“DFA”和“构造DFA时使用的字符集表”组成。
///
/// 字符集表已经展开进DFA的字符边中，保留它主要是为了展示完整的
/// 构造过程，也方便以后增加其他词法规则。
pub struct TinyLexer {
    pub dfa: Graph,
    pub char_sets: CharSetManager,
}

impl TinyLexer {
    /// 构造TINY语言的词法DFA。
    pub fn build() -> Self {
        let mut char_sets = CharSetManager::new();

        // 第一步：构造词法规则需要的基本字符集。
        //
        // letter = 'a'~'z' | 'A'~'Z'
        let lower_letters = char_sets.range('a', 'z');
        let upper_letters = char_sets.range('A', 'Z');
        let letters = char_sets.union_set_set(lower_letters, upper_letters);

        // digit = '0'~'9'
        let digits = char_sets.range('0', '9');

        // id_tail = letter | digit
        let id_tails = char_sets.union_set_set(letters, digits);

        // TINY注释由“{”开始、由“}”结束，注释体不能包含“}”。
        // 本实验按单字节ASCII字符处理，因此先创建'\0'~'\x7f'，
        // 再减去右花括号。
        let any_ascii = char_sets.range('\0', '\x7f');
        let comment_body = char_sets.difference(any_ascii, '}');

        // whitespace = (' ' | '\t' | '\r' | '\n')+
        let whitespace_first = char_sets.union_chars(' ', '\t');
        let whitespace_second = char_sets.union_set_char(whitespace_first, '\r');
        let whitespace = char_sets.union_set_char(whitespace_second, '\n');

        // 第二步：分别构造每条词法规则的NFA。
        //
        // 每个函数调用中的最后一个数字只是Graph的编号，不会影响DFA转移。
        // 真正决定接受类别的是后面的categorize函数。

        // id = letter . (letter | digit)*
        let id_letter = generate_basic_nfa(DriverType::CharSet, letters, 1);
        let id_tail = generate_basic_nfa(DriverType::CharSet, id_tails, 2);
        let id_tail_star = closure(&id_tail, 3);
        let id_nfa = categorize(product(&id_letter, &id_tail_star, 4), LexemeCategory::Id);

        // number = digit+
        let digit_nfa = generate_basic_nfa(DriverType::CharSet, digits, 5);
        let number_nfa = categorize(plus_closure(&digit_nfa, 6), LexemeCategory::Number);

        // assign = ':' . '='
        let colon_nfa = generate_basic_nfa(DriverType::Char, ':' as i32, 7);
        let equal_part_nfa = generate_basic_nfa(DriverType::Char, '=' as i32, 8);
        let assign_nfa = categorize(
            product(&colon_nfa, &equal_part_nfa, 9),
            LexemeCategory::Assign,
        );

        // relop = '<' | '>' | '='
        let less_nfa = generate_basic_nfa(DriverType::Char, '<' as i32, 10);
        let greater_nfa = generate_basic_nfa(DriverType::Char, '>' as i32, 11);
        let equal_nfa = generate_basic_nfa(DriverType::Char, '=' as i32, 12);
        let less_or_greater = union_nfa(&less_nfa, &greater_nfa, 13);
        let relop_nfa = categorize(
            union_nfa(&less_or_greater, &equal_nfa, 14),
            LexemeCategory::RelOp,
        );

        // addop = '+' | '-'
        let plus_nfa = generate_basic_nfa(DriverType::Char, '+' as i32, 15);
        let minus_nfa = generate_basic_nfa(DriverType::Char, '-' as i32, 16);
        let addop_nfa = categorize(union_nfa(&plus_nfa, &minus_nfa, 17), LexemeCategory::AddOp);

        // mulop = '*' | '/'
        let multiply_nfa = generate_basic_nfa(DriverType::Char, '*' as i32, 18);
        let divide_nfa = generate_basic_nfa(DriverType::Char, '/' as i32, 19);
        let mulop_nfa = categorize(
            union_nfa(&multiply_nfa, &divide_nfa, 20),
            LexemeCategory::MulOp,
        );

        // 分隔符 = ';' | ',' | '(' | ')'
        let semicolon_nfa = generate_basic_nfa(DriverType::Char, ';' as i32, 21);
        let comma_nfa = generate_basic_nfa(DriverType::Char, ',' as i32, 22);
        let left_paren_nfa = generate_basic_nfa(DriverType::Char, '(' as i32, 23);
        let right_paren_nfa = generate_basic_nfa(DriverType::Char, ')' as i32, 24);
        let punctuation1 = union_nfa(&semicolon_nfa, &comma_nfa, 25);
        let punctuation2 = union_nfa(&punctuation1, &left_paren_nfa, 26);
        let delimiter_nfa = categorize(
            union_nfa(&punctuation2, &right_paren_nfa, 27),
            LexemeCategory::Delimiter,
        );

        // comment = '{' . (character - '}')* . '}'
        let left_brace_nfa = generate_basic_nfa(DriverType::Char, '{' as i32, 28);
        let comment_body_nfa = generate_basic_nfa(DriverType::CharSet, comment_body, 29);
        let comment_body_star = closure(&comment_body_nfa, 30);
        let right_brace_nfa = generate_basic_nfa(DriverType::Char, '}' as i32, 31);
        let comment_prefix = product(&left_brace_nfa, &comment_body_star, 32);
        let comment_nfa = categorize(
            product(&comment_prefix, &right_brace_nfa, 33),
            LexemeCategory::Comment,
        );

        // whitespace = (' ' | '\t' | '\r' | '\n')+
        let whitespace_nfa = generate_basic_nfa(DriverType::CharSet, whitespace, 34);
        let whitespace_nfa = categorize(
            plus_closure(&whitespace_nfa, 35),
            LexemeCategory::Whitespace,
        );

        // 第三步：把所有词法NFA合并成一个词法NFA。
        let token_nfas = [
            id_nfa,
            number_nfa,
            assign_nfa,
            relop_nfa,
            addop_nfa,
            mulop_nfa,
            delimiter_nfa,
            comment_nfa,
            whitespace_nfa,
        ];
        let combined_nfa = union_token_nfas(&token_nfas, 100);

        // 第四步：子集构造要求一个输入字符只能对应一条DFA边。
        // 字符集边先展开成具体字符边，再执行NFA_to_DFA。
        let character_nfa = expand_char_set_edges(&combined_nfa, &char_sets);
        let dfa = nfa_to_dfa(&character_nfa, 101);

        Self { dfa, char_sets }
    }

    /// 用DFA扫描整个源程序，返回不含空白和注释的词法单元。
    pub fn scan(&self, source: &str) -> Result<Vec<Token>, LexError> {
        let input: Vec<char> = source.chars().collect();
        let mut tokens = Vec::new();
        let mut position = 0;

        while position < input.len() {
            let lexeme_start = position;
            let mut state = 0;
            let mut last_accept: Option<(usize, LexemeCategory)> = None;

            // 从当前字符开始尽量向后读，并记录最后一次到达接受状态的位置。
            // 这就是词法分析中的“最长匹配”：
            // 例如iff必须整体作为标识符，而不能先输出if再输出f。
            while position < input.len() {
                let next_state = self.dfa.edge_table.iter().find_map(|edge| {
                    if edge.from_state == state
                        && edge.driver_type == DriverType::Char
                        && edge.driver_id == input[position] as i32
                    {
                        Some(edge.next_state)
                    } else {
                        None
                    }
                });

                let Some(next_state) = next_state else {
                    break;
                };

                state = next_state;
                position += 1;

                if let Some(category) = self.state_category(state) {
                    if category != LexemeCategory::None {
                        last_accept = Some((position, category));
                    }
                }
            }

            let Some((lexeme_end, category)) = last_accept else {
                let (line, column) = source_position(&input, lexeme_start);
                return Err(LexError {
                    message: format!("无法识别字符 {:?}", input[lexeme_start]),
                    line,
                    column,
                });
            };

            let lexeme: String = input[lexeme_start..lexeme_end].iter().collect();

            // 最长匹配可能多读了一个字符，因此要退回到最后接受位置。
            position = lexeme_end;

            // 空白和注释参与DFA识别，但不交给后续语法分析器。
            if category == LexemeCategory::Whitespace || category == LexemeCategory::Comment {
                continue;
            }

            // TINY关键字本身也符合标识符规则。为了简化DFA，
            // 先统一识别为ID，再查询关键字表。
            let final_category = if category == LexemeCategory::Id && is_tiny_keyword(&lexeme) {
                LexemeCategory::Keyword
            } else {
                category
            };

            let (line, column) = source_position(&input, lexeme_start);
            tokens.push(Token {
                category: final_category,
                lexeme,
                line,
                column,
            });
        }

        Ok(tokens)
    }

    /// 打印DFA的转移表。连续且目标相同的字符会合并成一个范围。
    pub fn print_dfa(&self) {
        for state_id in 0..self.dfa.num_of_states {
            let mut transitions: Vec<(char, i32)> = self
                .dfa
                .edge_table
                .iter()
                .filter(|edge| edge.from_state == state_id && edge.driver_type == DriverType::Char)
                .filter_map(|edge| {
                    char::from_u32(edge.driver_id as u32).map(|input| (input, edge.next_state))
                })
                .collect();

            transitions.sort_unstable_by_key(|(input, _)| *input);

            let category = self
                .state_category(state_id)
                .unwrap_or(LexemeCategory::None);
            println!("状态 {state_id} [{}]", category.name());

            if transitions.is_empty() {
                println!("  无出边");
                continue;
            }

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

                let target_category = self.state_category(target).unwrap_or(LexemeCategory::None);
                println!(
                    "  {} -> 状态 {target} [{}]",
                    display_char_range(start, end),
                    target_category.name()
                );
                index += 1;
            }
        }
    }

    fn state_category(&self, state_id: i32) -> Option<LexemeCategory> {
        self.dfa
            .state_table
            .iter()
            .find(|state| state.state_id == state_id)
            .map(|state| state.category)
    }
}

/// 把NFA中所有满足条件的结束状态标记为指定词法类别。
fn categorize(mut nfa: Graph, category: LexemeCategory) -> Graph {
    for state in &mut nfa.state_table {
        if state.state_type == StateType::Match {
            state.category = category;
        }
    }
    nfa
}

/// 合并多条词法规则的NFA。
///
/// 普通正则表达式的union_nfa只保留一个全局结束状态，因此会丢失
/// “这个单词是ID，那个单词是NUMBER”的区别。词法分析需要保留每个
/// 子NFA自己的接受状态，所以这里新建一个总起点，用空边分别连接
/// 各个子NFA的起点，而不把它们原来的接受状态降级。
///
/// 1. 新建一个总起点。
// 2. 从总起点用 ε 边连接每个子 NFA 的起点。
// 3. 保留每个子 NFA 原本的 Match 状态。
// 4. 保留每个 Match 状态的 category。
// 所以子 NFA 可以同时有多个接受状态，只是在 DFA 构造时需要根据优先级选一个类别
fn union_token_nfas(patterns: &[Graph], graph_id: i32) -> Graph {
    let mut state_table = vec![State {
        state_id: 0,
        state_type: StateType::Unmatch,
        category: LexemeCategory::None,
    }];
    let mut edge_table = Vec::new();
    let mut next_state_id = 1;

    for pattern in patterns {
        let offset = next_state_id;

        // 复制子NFA的状态。StateType::Match和category必须保留，
        // DFA的接受状态依靠它们判断当前单词的类别。
        for state in &pattern.state_table {
            state_table.push(State {
                state_id: state.state_id + offset,
                state_type: state.state_type,
                category: state.category,
            });
        }

        // 复制子NFA的边，并把状态编号整体平移。
        for edge in &pattern.edge_table {
            edge_table.push(Edge {
                from_state: edge.from_state + offset,
                next_state: edge.next_state + offset,
                driver_id: edge.driver_id,
                driver_type: edge.driver_type,
            });
        }

        // 从新的总起点空转移到该子NFA的起点。
        edge_table.push(Edge {
            from_state: 0,
            next_state: offset,
            driver_id: 0,
            driver_type: DriverType::Null,
        });

        next_state_id += pattern.num_of_states;
    }

    Graph {
        graph_id,
        num_of_states: next_state_id,
        edge_table,
        state_table,
    }
}

/// 把字符集边展开成一条条具体字符边。
///
/// 例如边上的driver_id指向字符集{'a','b'}时，展开为'a'和'b'两条边。
/// nfa_to_dfa按(driver_type, driver_id)枚举字母表，如果不展开，
/// 字符集中的'a'和单独字符'a'会被错误地当成两个不同输入符号。
/// 字符集 ID 是字符集的内部编号，不是输入字符本身。子集构造和扫描阶段需要统一按实际字符建立转移，所以要在 NFA→DFA 前展开。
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

fn is_tiny_keyword(lexeme: &str) -> bool {
    matches!(
        lexeme,
        "if" | "then" | "else" | "end" | "repeat" | "until" | "read" | "write"
    )
}

fn source_position(input: &[char], position: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;

    for &input_char in &input[..position] {
        if input_char == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }

    (line, column)
}

fn display_char_range(start: char, end: char) -> String {
    if start == end {
        display_char(start)
    } else {
        format!("{}-{}", display_char(start), display_char(end))
    }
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

fn state_label(state: &State) -> String {
    let state_type = match state.state_type {
        StateType::Match => "MATCH",
        StateType::Unmatch => "UNMATCH",
    };
    format!("{state_type}/{}", state.category.name())
}

fn print_graph(graph: &Graph, title: &str) {
    println!("{title}：共 {} 个状态", graph.num_of_states);

    for state_id in 0..graph.num_of_states {
        let category = graph
            .state_table
            .iter()
            .find(|state| state.state_id == state_id)
            .map(state_label)
            .unwrap_or_else(|| "UNMATCH/NONE".to_string());
        println!("状态 {state_id} [{category}]");

        let outgoing: Vec<&Edge> = graph
            .edge_table
            .iter()
            .filter(|edge| edge.from_state == state_id)
            .collect();

        if outgoing.is_empty() {
            println!("  无出边");
            continue;
        }

        for edge in outgoing
            .iter()
            .filter(|edge| edge.driver_type == DriverType::Null)
        {
            println!("  ε -> 状态 {}", edge.next_state);
        }

        let mut char_edges: Vec<(char, i32)> = outgoing
            .iter()
            .filter(|edge| edge.driver_type == DriverType::Char)
            .filter_map(|edge| {
                char::from_u32(edge.driver_id as u32).map(|input| (input, edge.next_state))
            })
            .collect();
        char_edges.sort_unstable_by_key(|(input, target)| (*input, *target));

        let mut index = 0;
        while index < char_edges.len() {
            let start = char_edges[index].0;
            let target = char_edges[index].1;
            let mut end = start;

            while index + 1 < char_edges.len()
                && char_edges[index + 1].1 == target
                && char_edges[index + 1].0 as u32 == end as u32 + 1
            {
                index += 1;
                end = char_edges[index].0;
            }

            println!("  {} -> 状态 {target}", display_char_range(start, end));
            index += 1;
        }

        for edge in outgoing
            .iter()
            .filter(|edge| edge.driver_type == DriverType::CharSet)
        {
            println!("  字符集#{} -> 状态 {}", edge.driver_id, edge.next_state);
        }
    }
}

fn build_abb_automata() -> (Graph, Graph) {
    let mut char_sets = CharSetManager::new();
    let ab_char_set_id = char_sets.union_chars('a', 'b');

    let ab_nfa = generate_basic_nfa(DriverType::CharSet, ab_char_set_id, 1);
    let ab_star_nfa = closure(&ab_nfa, 2);

    let a_nfa = generate_basic_nfa(DriverType::Char, 'a' as i32, 3);
    let r3 = product(&ab_star_nfa, &a_nfa, 4);

    let b1_nfa = generate_basic_nfa(DriverType::Char, 'b' as i32, 5);
    let r4 = product(&r3, &b1_nfa, 6);

    let b2_nfa = generate_basic_nfa(DriverType::Char, 'b' as i32, 7);
    let abb_nfa = product(&r4, &b2_nfa, 8);
    let expanded_nfa = expand_char_set_edges(&abb_nfa, &char_sets);
    let dfa = nfa_to_dfa(&expanded_nfa, 9);

    (expanded_nfa, dfa)
}

/// `cargo run -- abb` 的演示入口：
/// 先输出 `(a|b)*abb` 的 NFA，再输出子集构造得到的 DFA。
pub fn run_abb_demo() {
    let (nfa, dfa) = build_abb_automata();
    print_graph(&nfa, "(a|b)*abb 的 NFA");
    println!();
    print_graph(&dfa, "(a|b)*abb 的 DFA");
}

/// 命令行入口：cargo run -- tiny [源文件路径]
pub fn run_demo(path: Option<&str>) -> Result<(), Box<dyn Error>> {
    if path.is_none() {
        run_abb_demo();
        println!();
    }

    let source = match path {
        Some(path) => fs::read_to_string(path)?,
        None => include_str!("../sample.tny").to_string(),
    };

    let lexer = TinyLexer::build();

    println!("TINY词法DFA：共{}个状态", lexer.dfa.num_of_states);
    println!(
        "构造DFA使用的字符集表：共{}行",
        lexer.char_sets.p_char_set_table.len()
    );
    println!("DFA转移表：");
    lexer.print_dfa();

    let tokens = lexer.scan(&source)?;
    println!();
    println!("sample.tny词法单元（空白和注释已过滤）：");
    println!("{:>4} {:<6} {:<10} {}", "行", "列", "类别", "单词");

    for token in tokens {
        println!(
            "{:>4} {:<6} {:<10} {}",
            token.line,
            token.column,
            token.category.name(),
            token.lexeme
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_tiny_sample_program() {
        let lexer = TinyLexer::build();
        let source = include_str!("../sample.tny");
        let tokens = lexer.scan(source).expect("sample.tny应当可以正确扫描");

        let actual: Vec<(&str, String)> = tokens
            .iter()
            .map(|token| (token.category.name(), token.lexeme.clone()))
            .collect();

        let expected = vec![
            ("KEYWORD", "read".to_string()),
            ("ID", "x".to_string()),
            ("DELIMITER", ";".to_string()),
            ("KEYWORD", "if".to_string()),
            ("NUMBER", "0".to_string()),
            ("RELOP", "<".to_string()),
            ("ID", "x".to_string()),
            ("KEYWORD", "then".to_string()),
            ("ID", "fact".to_string()),
            ("ASSIGN", ":=".to_string()),
            ("NUMBER", "1".to_string()),
            ("DELIMITER", ";".to_string()),
            ("KEYWORD", "repeat".to_string()),
            ("ID", "fact".to_string()),
            ("ASSIGN", ":=".to_string()),
            ("ID", "fact".to_string()),
            ("MULOP", "*".to_string()),
            ("ID", "x".to_string()),
            ("DELIMITER", ";".to_string()),
            ("ID", "x".to_string()),
            ("ASSIGN", ":=".to_string()),
            ("ID", "x".to_string()),
            ("ADDOP", "-".to_string()),
            ("NUMBER", "1".to_string()),
            ("KEYWORD", "until".to_string()),
            ("ID", "x".to_string()),
            ("RELOP", "=".to_string()),
            ("NUMBER", "0".to_string()),
            ("DELIMITER", ";".to_string()),
            ("KEYWORD", "write".to_string()),
            ("ID", "fact".to_string()),
            ("KEYWORD", "end".to_string()),
        ];

        assert_eq!(actual, expected);
    }

    #[test]
    fn assign_operator_is_one_token() {
        let lexer = TinyLexer::build();
        let tokens = lexer.scan(":=").expect(":=应当被识别为赋值号");

        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].category, LexemeCategory::Assign);
        assert_eq!(tokens[0].lexeme, ":=");
    }

    #[test]
    fn identifier_uses_longest_match() {
        let lexer = TinyLexer::build();
        let tokens = lexer.scan("iff").expect("iff应当是标识符");

        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].category, LexemeCategory::Id);
        assert_eq!(tokens[0].lexeme, "iff");
    }

    #[test]
    fn invalid_character_reports_error() {
        let lexer = TinyLexer::build();
        let error = lexer.scan("@").expect_err("@不是TINY合法字符");

        assert_eq!(error.line, 1);
        assert_eq!(error.column, 1);
    }

    #[test]
    fn abb_demo_builds_both_nfa_and_dfa() {
        let (nfa, dfa) = build_abb_automata();

        assert!(nfa.num_of_states > 0);
        assert!(dfa.num_of_states > 0);
        assert!(
            nfa.edge_table
                .iter()
                .any(|edge| edge.driver_type == DriverType::Null)
        );
        assert!(
            dfa.state_table
                .iter()
                .any(|state| state.state_type == StateType::Match)
        );
    }
}
