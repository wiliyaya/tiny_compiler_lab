use std::error::Error;
use std::fmt;

use crate::char_set::CharSetManager;
use crate::grammar_analysis::{Grammar, GrammarBuilder, tiny_grammar};
use crate::lr_analysis::{ActionType, Lr0Automaton, SlrParseTable};
use crate::regex_tool::{CompiledRegexTool, compile_spec};
use crate::test2::LexemeCategory;
use crate::tiny_lexer::{TinyLexer, Token};

#[derive(Debug)]
struct ExamError(String);

impl fmt::Display for ExamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ExamError {}

struct ParseReport {
    tokens: Vec<Token>,
    reductions: Vec<String>,
}

/// 现场验收题的完整演示入口。
pub fn run_all() -> Result<(), Box<dyn Error>> {
    task1();
    task2()?;
    task3();
    let original_report = task4()?;
    task5a()?;
    task5b();
    task5c(&original_report)?;
    print_all_lr_item_sets();
    Ok(())
}

fn task1() {
    println!("===== 1. 字符集运算 =====");

    let mut char_sets = CharSetManager::new();
    let first = char_sets.union_chars('1', '3');
    let range = char_sets.range('5', '7');
    let union = char_sets.union_set_set(first, range);
    let result = char_sets.difference(union, '2');

    println!("union('1','3') = {}", render_char_set(&char_sets, first));
    println!("range('5','7') = {}", render_char_set(&char_sets, range));
    println!(
        "union 后再差去 '2' = {}",
        render_char_set(&char_sets, result)
    );
}

fn task2() -> Result<(), Box<dyn Error>> {
    println!("\n===== 2. ((a|b)(a|b))*a 的 DFA =====");

    let star_tool = compile_exam_regex(false)?;
    star_tool.print_dfa();
    print_regex_results(&star_tool, &["a", "aaa", "abba", "aba", "b", "abab"]);

    Ok(())
}

fn compile_exam_regex(plus: bool) -> Result<CompiledRegexTool, Box<dyn Error>> {
    let repeat = if plus { "+" } else { "*" };
    let specification = format!(
        "ab = 'a' | 'b'\n\
         pair = ab ab\n\
         @lexeme = pair{repeat} 'a'\n"
    );
    Ok(compile_spec(&specification)?)
}

fn print_regex_results(tool: &CompiledRegexTool, inputs: &[&str]) {
    println!("DFA 状态数：{}，测试结果：", tool.dfa.graph.num_of_states);
    for input in inputs {
        let accepted = regex_accepts_whole(tool, input);
        println!("  {input:<6} -> {}", if accepted { "接受" } else { "拒绝" });
    }
}

fn regex_accepts_whole(tool: &CompiledRegexTool, input: &str) -> bool {
    matches!(
        tool.scan(input),
        Ok(tokens) if tokens.len() == 1 && tokens[0].lexeme == input
    )
}

fn task3() {
    println!("\n===== 3. G_neg 的 LR(0) DFA =====");

    let grammar = g_neg_grammar(false);
    let mut automaton = Lr0Automaton::build(&grammar);
    let table = automaton.build_slr_table();

    println!("G_neg 状态总数：{}", automaton.p_item_set_table.len());
    let left_paren = symbol_id_by_name(&automaton.grammar, "(");
    let transition = automaton
        .p_edge_table
        .iter()
        .find(|edge| edge.from_item_set == 0 && edge.driver_symbol == left_paren)
        .expect("G_neg 的 I0 必须存在 ( 转移");
    println!("GOTO(I0, \"(\") = I{}", transition.to_item_set);

    if let Some(action) = table
        .p_action_cell_table
        .iter()
        .find(|action| action.state_id == 0 && action.terminal_symbol_id == left_paren)
    {
        println!("ACTION[I0, (] = {}", table.format_action(action));
    }

    if table.conflicts.is_empty() {
        println!("G_neg 没有移入/规约冲突。");
    } else {
        println!("G_neg 的移入/规约冲突：");
        for conflict in &table.conflicts {
            println!(
                "  状态 I{}，输入符 `{}`：{} 与 {}",
                conflict.state_id,
                automaton.grammar.symbol_name(conflict.terminal_symbol_id),
                table.format_action(&conflict.existing_action),
                table.format_action(&conflict.new_action)
            );
        }
    }
}

fn g_neg_grammar(with_x: bool) -> Grammar {
    let mut builder = GrammarBuilder::new();
    let s = builder.add_nonterminal("S");
    let l = builder.add_nonterminal("L");
    let left_paren = builder.add_terminal("(", LexemeCategory::Delimiter);
    let right_paren = builder.add_terminal(")", LexemeCategory::Delimiter);
    let comma = builder.add_terminal(",", LexemeCategory::Delimiter);
    let a = builder.add_terminal("a", LexemeCategory::Id);

    builder.set_root(s);
    builder.add_production(s, &[left_paren, l, right_paren]);
    builder.add_production(s, &[a]);
    builder.add_production(l, &[l, comma, s]);
    builder.add_production(l, &[s]);

    if with_x {
        let x = builder.add_terminal("x", LexemeCategory::Id);
        builder.add_production(s, &[x]);
    }

    builder.build()
}

fn task4() -> Result<ParseReport, Box<dyn Error>> {
    println!("\n===== 4. TINY 词法与 SLR 归约 =====");

    let original = "x := ( y + 2 ) * 3";
    let report1 = parse_tiny_source(original)?;
    print_parse_report(original, &report1);

    Ok(report1)
}

fn task5a() -> Result<(), Box<dyn Error>> {
    println!("\n===== 5(a). 将 * 改为 + 后重测 =====");
    let plus_tool = compile_exam_regex(true)?;
    plus_tool.print_dfa();
    print_regex_results(&plus_tool, &["a", "aaa", "abba", "aba", "b", "abab"]);
    Ok(())
}

fn task5b() {
    println!("\n===== 5(b). G_neg 加入 S -> x =====");
    let mut extended = Lr0Automaton::build(&g_neg_grammar(true));
    let extended_table = extended.build_slr_table();
    println!(
        "加入 S -> x 后状态总数：{}，冲突数：{}",
        extended.p_item_set_table.len(),
        extended_table.conflicts.len()
    );
}

fn task5c(original_report: &ParseReport) -> Result<(), Box<dyn Error>> {
    println!("\n===== 5(c). 标识符和数字改名后重跑 =====");
    let renamed = "alpha := ( beta + 7 ) * 9";
    let report2 = parse_tiny_source(renamed)?;
    print_parse_report(renamed, &report2);

    println!(
        "归约次数：原名输入 {}，改名输入 {}，{}",
        original_report.reductions.len(),
        report2.reductions.len(),
        if original_report.reductions.len() == report2.reductions.len() {
            "一致"
        } else {
            "不一致"
        }
    );

    Ok(())
}

fn print_all_lr_item_sets() {
    println!("\n===== 附录：G_neg 的全部 LR(0) 项集 =====");
    print_lr_item_sets("G_neg", g_neg_grammar(false));
    print_lr_item_sets("G_neg + S -> x", g_neg_grammar(true));
}

fn print_lr_item_sets(title: &str, grammar: Grammar) {
    let automaton = Lr0Automaton::build(&grammar);
    println!("\n{title}，状态总数：{}", automaton.p_item_set_table.len());

    for item_set in &automaton.p_item_set_table {
        println!("I{}:", item_set.state_id);
        for item in &item_set.p_item_table {
            println!("  {}", automaton.format_item(item));
        }
    }
}

fn parse_tiny_source(source: &str) -> Result<ParseReport, Box<dyn Error>> {
    let lexer = TinyLexer::build();
    let tokens = lexer.scan(source)?;
    let mut automaton = Lr0Automaton::build(&tiny_grammar());
    let table = automaton.build_slr_table();

    let mut input_symbols = Vec::with_capacity(tokens.len() + 1);
    for token in &tokens {
        input_symbols.push(token_to_symbol(&automaton.grammar, token)?);
    }
    input_symbols.push(automaton.grammar.end_symbol);

    let mut state_stack = vec![automaton.startup_item_set];
    let mut input_position = 0;
    let mut reductions = Vec::new();

    loop {
        let state = *state_stack
            .last()
            .expect("the LR parser always has a state");
        let lookahead = *input_symbols
            .get(input_position)
            .unwrap_or(&automaton.grammar.end_symbol);
        let action = find_action(&table, state, lookahead).ok_or_else(|| {
            ExamError(format!(
                "TINY SLR 表缺少 ACTION[I{state}, {}]",
                automaton.grammar.symbol_name(lookahead)
            ))
        })?;

        match action.action_type {
            ActionType::Shift => {
                state_stack.push(action.id);
                input_position += 1;
            }
            ActionType::Reduce => {
                let production = &automaton.grammar.p_production_table[action.id];
                let body_len = production.p_body_symbol_table.len();
                let head = production.head_symbol;
                let reduction = format_reduction(
                    &automaton.grammar,
                    production.head_symbol,
                    &production.p_body_symbol_table,
                );

                for _ in 0..body_len {
                    state_stack.pop();
                }

                let goto_state = find_goto(
                    &table,
                    *state_stack.last().expect("state stack cannot be empty"),
                    head,
                )
                .ok_or_else(|| {
                    ExamError(format!(
                        "TINY SLR 表缺少 GOTO[I{}, {}]",
                        state_stack.last().copied().unwrap_or(0),
                        automaton.grammar.symbol_name(head)
                    ))
                })?;

                state_stack.push(goto_state);
                reductions.push(reduction);
            }
            ActionType::Accept => break,
        }
    }

    Ok(ParseReport { tokens, reductions })
}

fn token_to_symbol(grammar: &Grammar, token: &Token) -> Result<usize, ExamError> {
    let name = match token.category {
        LexemeCategory::Keyword => token.lexeme.as_str(),
        LexemeCategory::Id => "id",
        LexemeCategory::Number => "number",
        LexemeCategory::Assign => ":=",
        LexemeCategory::RelOp
        | LexemeCategory::AddOp
        | LexemeCategory::MulOp
        | LexemeCategory::Delimiter => token.lexeme.as_str(),
        _ => {
            return Err(ExamError(format!(
                "TINY 词法单元不能进入文法：{}",
                token.lexeme
            )));
        }
    };

    grammar
        .p_grammar_symbol_table
        .iter()
        .enumerate()
        .find(|(symbol_id, symbol)| grammar.is_terminal(*symbol_id) && symbol.name() == name)
        .map(|(symbol_id, _)| symbol_id)
        .ok_or_else(|| ExamError(format!("TINY 文法中找不到终结符 `{name}`")))
}

fn find_action(
    table: &SlrParseTable,
    state: usize,
    terminal: usize,
) -> Option<&crate::lr_analysis::ActionCell> {
    table
        .p_action_cell_table
        .iter()
        .find(|action| action.state_id == state && action.terminal_symbol_id == terminal)
}

fn find_goto(table: &SlrParseTable, state: usize, nonterminal: usize) -> Option<usize> {
    table
        .p_goto_cell_table
        .iter()
        .find(|goto| goto.state_id == state && goto.nonterminal_symbol_id == nonterminal)
        .map(|goto| goto.next_state_id)
}

fn format_reduction(grammar: &Grammar, head: usize, body: &[usize]) -> String {
    let head_name = grammar.symbol_name(head);
    if body.is_empty() {
        return format!("{head_name}←ε");
    }
    let body_names = body
        .iter()
        .map(|symbol_id| grammar.symbol_name(*symbol_id))
        .collect::<Vec<_>>()
        .join(" ");
    format!("{head_name}←{body_names}")
}

fn print_parse_report(source: &str, report: &ParseReport) {
    println!("输入：{source}");
    println!("Token：");
    for token in &report.tokens {
        println!("  {:<10} {}", token.category.name(), token.lexeme);
    }
    println!("归约序列（共 {} 次）：", report.reductions.len());
    for (index, reduction) in report.reductions.iter().enumerate() {
        println!("  {:>2}. {reduction}", index + 1);
    }
}

fn symbol_id_by_name(grammar: &Grammar, name: &str) -> usize {
    grammar
        .p_grammar_symbol_table
        .iter()
        .position(|symbol| symbol.name() == name)
        .unwrap_or_else(|| panic!("grammar symbol `{name}` does not exist"))
}

fn render_char_set(char_sets: &CharSetManager, index_id: i32) -> String {
    let mut segments: Vec<(char, char)> = char_sets
        .p_char_set_table
        .iter()
        .filter(|segment| segment.index_id == index_id)
        .map(|segment| (segment.from_char, segment.to_char))
        .collect();
    segments.sort_unstable();

    let rendered = segments
        .into_iter()
        .map(|(from, to)| {
            if from == to {
                from.to_string()
            } else {
                format!("{from}-{to}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{{{rendered}}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task1_character_set_has_expected_ranges() {
        let mut char_sets = CharSetManager::new();
        let first = char_sets.union_chars('1', '3');
        let range = char_sets.range('5', '7');
        let union = char_sets.union_set_set(first, range);
        let result = char_sets.difference(union, '2');

        assert_eq!(render_char_set(&char_sets, result), "{1, 3, 5-7}");
    }

    #[test]
    fn task2_regex_accepts_expected_strings() {
        let tool = compile_exam_regex(false).expect("exam regex should compile");
        assert!(regex_accepts_whole(&tool, "a"));
        assert!(!regex_accepts_whole(&tool, "abba"));
    }

    #[test]
    fn task4_tiny_reductions_are_stable_after_renaming() {
        let first = parse_tiny_source("x := ( y + 2 ) * 3").expect("TINY source should parse");
        let second = parse_tiny_source("alpha := ( beta + 7 ) * 9")
            .expect("renamed TINY source should parse");

        assert_eq!(first.reductions.len(), second.reductions.len());
        assert!(!first.reductions.is_empty());
    }
}
