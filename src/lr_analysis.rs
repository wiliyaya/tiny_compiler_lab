use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::grammar_analysis::{
    Grammar, GrammarSymbol, NonTerminalSymbol, Production, ProductionId, SymbolId, SymbolSet,
};
use crate::test2::LexemeCategory;

/// 项集状态在 `p_item_set_table` 中的下标。
pub type ItemSetId = usize;

/// 对应指导书中的 ItemCategoy。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemCategory {
    /// 核心项：由前一状态经过文法符后直接产生。
    Core,
    /// 非核心项：由闭包运算补充产生。
    NonCore,
}

impl ItemCategory {
    /// 返回用于演示输出的类别名称。
    pub fn name(self) -> &'static str {
        match self {
            ItemCategory::Core => "CORE",
            ItemCategory::NonCore => "NONCORE",
        }
    }
}

/// 对应指导书中的 LR0Item。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lr0Item {
    /// 项目所属的产生式 ID。
    pub production_id: ProductionId,
    /// 圆点在产生式右部中的位置。
    pub dot_position: usize,
    /// 核心项或非核心项。判断两个项目是否相同时不比较该字段。
    pub item_category: ItemCategory,
}

impl Lr0Item {
    /// 创建一个核心项。
    pub fn core(production_id: ProductionId) -> Self {
        Self {
            production_id,
            dot_position: 0,
            item_category: ItemCategory::Core,
        }
    }

    /// 创建指定圆点位置的核心项。
    pub fn core_at(production_id: ProductionId, dot_position: usize) -> Self {
        Self {
            production_id,
            dot_position,
            item_category: ItemCategory::Core,
        }
    }

    /// 返回用于判断项目身份和项集等价性的键。
    ///
    /// Core/NonCore 只表示项目在当前项集中的来源，
    /// 不参与项目集合的比较，否则同一个项目会被重复保存。
    pub fn key(&self) -> (ProductionId, usize) {
        (self.production_id, self.dot_position)
    }
}

/// 对应指导书中的 ItemSet。
#[derive(Debug, Clone)]
pub struct ItemSet {
    /// 状态序号。
    pub state_id: ItemSetId,
    /// 该状态包含的 LR(0) 项目。
    pub p_item_table: Vec<Lr0Item>,
}

impl ItemSet {
    /// 返回与顺序无关的项目集合键，用于查找相同项集。
    pub fn item_keys(&self) -> Vec<(ProductionId, usize)> {
        let mut keys: Vec<(ProductionId, usize)> =
            self.p_item_table.iter().map(Lr0Item::key).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

/// 对应指导书中的 TransitionEdge。
///
/// 指导书使用指针表示起止项集；Rust 版本使用状态 ID，
/// 避免自引用结构，同时保持相同的逻辑关系。
#[derive(Debug, Clone)]
pub struct TransitionEdge {
    /// 驱动该变迁的文法符。
    pub driver_symbol: SymbolId,
    /// 出发状态。
    pub from_item_set: ItemSetId,
    /// 到达状态。
    pub to_item_set: ItemSetId,
}

/// LR(0) 文法的 DFA。
///
/// 除指导书要求的开始项集和变迁表外，还保存完整项集表、
/// 增广文法和增广开始产生式的 ID，便于构造 SLR(1) 分析表。
#[derive(Debug, Clone)]
pub struct Lr0Automaton {
    /// 增广后的文法 `S' -> S`。
    pub grammar: Grammar,
    /// 开始项集的状态 ID，通常为 0。
    pub startup_item_set: ItemSetId,
    /// 所有项集状态。
    pub p_item_set_table: Vec<ItemSet>,
    /// 所有状态变迁边。
    pub p_edge_table: Vec<TransitionEdge>,
    /// 增广开始产生式 `S' -> S` 的 ID。
    pub start_production_id: ProductionId,
    /// 增广前的原开始符 ID。
    pub original_root_symbol: SymbolId,
}

impl Lr0Automaton {
    /// 为一个文法构造完整的 LR(0) 项集族和 DFA。
    pub fn build(grammar: &Grammar) -> Self {
        let (grammar, start_production_id, original_root_symbol) = augment_grammar(grammar);

        let start_item = Lr0Item::core(start_production_id);
        let mut startup_item_set = ItemSet {
            state_id: 0,
            p_item_table: vec![start_item],
        };

        let mut automaton = Self {
            grammar,
            startup_item_set: 0,
            p_item_set_table: Vec::new(),
            p_edge_table: Vec::new(),
            start_production_id,
            original_root_symbol,
        };

        // 状态 0 只从增广开始项目出发，闭包后得到开始项集。
        automaton.get_closure(&mut startup_item_set);
        automaton.p_item_set_table.push(startup_item_set);

        // 每处理完一个状态，就可能新增若干后继状态。
        // 由于新状态追加到表尾，遍历到表尾即可处理完整项集族。
        let mut state_id = 0;
        while state_id < automaton.p_item_set_table.len() {
            automaton.exhaust_transition(state_id);
            state_id += 1;
        }

        automaton
    }

    /// 求一个项集的 LR(0) 闭包，对应函数 `getClosure`。
    ///
    /// 对项目 `A -> α . B β`，把 B 的所有产生式 `B -> γ`
    /// 以 `B -> . γ` 的非核心项目加入当前项集，并继续扩展新项目。
    pub fn get_closure(&self, item_set: &mut ItemSet) {
        let core_keys: BTreeSet<(ProductionId, usize)> = item_set
            .p_item_table
            .iter()
            .filter(|item| item.item_category == ItemCategory::Core)
            .map(Lr0Item::key)
            .collect();
        let mut all_keys: BTreeSet<(ProductionId, usize)> =
            item_set.p_item_table.iter().map(Lr0Item::key).collect();
        let mut pending: VecDeque<(ProductionId, usize)> = all_keys.iter().copied().collect();

        while let Some((production_id, dot_position)) = pending.pop_front() {
            let production = &self.grammar.p_production_table[production_id];
            let Some(next_symbol) = production.p_body_symbol_table.get(dot_position).copied()
            else {
                continue;
            };
            if !self.grammar.is_nonterminal(next_symbol) {
                continue;
            }

            let productions = self
                .grammar
                .nonterminal(next_symbol)
                .p_production_table
                .clone();
            for child_production_id in productions {
                let child_key = (child_production_id, 0);
                if all_keys.insert(child_key) {
                    pending.push_back(child_key);
                }
            }
        }

        item_set.p_item_table = all_keys
            .into_iter()
            .map(|(production_id, dot_position)| Lr0Item {
                production_id,
                dot_position,
                item_category: if core_keys.contains(&(production_id, dot_position)) {
                    ItemCategory::Core
                } else {
                    ItemCategory::NonCore
                },
            })
            .collect();
    }

    /// 穷举一个状态的所有变迁，对应函数 `exhaustTransition`。
    ///
    /// 对圆点后的每个文法符 X：
    /// 1. 收集所有 `A -> α . X β` 的圆点后移项目作为后继项集核心；
    /// 2. 对核心项求闭包；
    /// 3. 若后继项集已存在则复用状态号，否则创建新状态；
    /// 4. 添加一条以 X 为驱动符的变迁边。
    pub fn exhaust_transition(&mut self, state_id: ItemSetId) -> Vec<ItemSetId> {
        let state_items = self.p_item_set_table[state_id].p_item_table.clone();
        let mut driver_symbols = BTreeSet::new();

        for item in &state_items {
            if let Some(symbol_id) = self.next_symbol(item) {
                driver_symbols.insert(symbol_id);
            }
        }

        let mut new_state_ids = Vec::new();

        for driver_symbol in driver_symbols {
            let mut successor_kernel = BTreeSet::new();
            for item in &state_items {
                if self.next_symbol(item) == Some(driver_symbol) {
                    successor_kernel.insert((item.production_id, item.dot_position + 1));
                }
            }

            let mut successor = ItemSet {
                state_id: 0,
                p_item_table: successor_kernel
                    .into_iter()
                    .map(|(production_id, dot_position)| {
                        Lr0Item::core_at(production_id, dot_position)
                    })
                    .collect(),
            };
            self.get_closure(&mut successor);

            let successor_key = successor.item_keys();
            let target_state_id =
                if let Some(existing_state_id) = self.find_item_set(&successor_key) {
                    existing_state_id
                } else {
                    let new_state_id = self.p_item_set_table.len();
                    successor.state_id = new_state_id;
                    self.p_item_set_table.push(successor);
                    new_state_ids.push(new_state_id);
                    new_state_id
                };

            let edge_already_exists = self.p_edge_table.iter().any(|edge| {
                edge.from_item_set == state_id
                    && edge.driver_symbol == driver_symbol
                    && edge.to_item_set == target_state_id
            });
            if !edge_already_exists {
                self.p_edge_table.push(TransitionEdge {
                    driver_symbol,
                    from_item_set: state_id,
                    to_item_set: target_state_id,
                });
            }
        }

        new_state_ids
    }

    /// 构造 SLR(1) 语法分析表，并同时收集所有冲突。
    pub fn build_slr_table(&mut self) -> SlrParseTable {
        self.grammar.solve_all_first_and_follow();

        let mut action_map: BTreeMap<(ItemSetId, SymbolId), ActionCell> = BTreeMap::new();
        let mut goto_map: BTreeMap<(ItemSetId, SymbolId), GotoCell> = BTreeMap::new();
        let mut conflicts = Vec::new();

        // 移入动作和 GOTO 动作直接来自 LR(0) DFA 的变迁边。
        for edge in &self.p_edge_table {
            if self.grammar.is_terminal(edge.driver_symbol) {
                insert_action(
                    &mut action_map,
                    &mut conflicts,
                    ActionCell {
                        state_id: edge.from_item_set,
                        terminal_symbol_id: edge.driver_symbol,
                        action_type: ActionType::Shift,
                        id: edge.to_item_set,
                    },
                );
            } else if self.grammar.is_nonterminal(edge.driver_symbol) {
                goto_map.insert(
                    (edge.from_item_set, edge.driver_symbol),
                    GotoCell {
                        state_id: edge.from_item_set,
                        nonterminal_symbol_id: edge.driver_symbol,
                        next_state_id: edge.to_item_set,
                    },
                );
            }
        }

        // 规约动作来自圆点位于产生式末尾的项目。
        // SLR(1) 使用头部非终结符的 FOLLOW 集合作为向前看符号。
        for item_set in &self.p_item_set_table {
            for item in &item_set.p_item_table {
                let production = &self.grammar.p_production_table[item.production_id];
                if item.dot_position != production.p_body_symbol_table.len() {
                    continue;
                }

                if item.production_id == self.start_production_id {
                    // S' -> S . 在输入结束符 $ 上执行接受动作。
                    insert_action(
                        &mut action_map,
                        &mut conflicts,
                        ActionCell {
                            state_id: item_set.state_id,
                            terminal_symbol_id: self.grammar.end_symbol,
                            action_type: ActionType::Accept,
                            id: 0,
                        },
                    );
                    continue;
                }

                let follow_set = self
                    .grammar
                    .nonterminal(production.head_symbol)
                    .p_follow_set
                    .clone();
                for terminal_symbol_id in follow_set {
                    if self.grammar.is_terminal(terminal_symbol_id) {
                        insert_action(
                            &mut action_map,
                            &mut conflicts,
                            ActionCell {
                                state_id: item_set.state_id,
                                terminal_symbol_id,
                                action_type: ActionType::Reduce,
                                id: item.production_id,
                            },
                        );
                    }
                }
            }
        }

        SlrParseTable {
            p_action_cell_table: action_map.into_values().collect(),
            p_goto_cell_table: goto_map.into_values().collect(),
            conflicts,
        }
    }

    /// 返回项目圆点后的文法符；圆点已在末尾时返回 `None`。
    fn next_symbol(&self, item: &Lr0Item) -> Option<SymbolId> {
        self.grammar.p_production_table[item.production_id]
            .p_body_symbol_table
            .get(item.dot_position)
            .copied()
    }

    /// 在已有项集表中查找项目集合键完全相同的状态。
    fn find_item_set(&self, key: &[(ProductionId, usize)]) -> Option<ItemSetId> {
        self.p_item_set_table
            .iter()
            .find(|item_set| item_set.item_keys() == key)
            .map(|item_set| item_set.state_id)
    }

    /// 把项目格式化为 `A -> α . β [CORE]` 形式。
    pub fn format_item(&self, item: &Lr0Item) -> String {
        let production = &self.grammar.p_production_table[item.production_id];
        let head_name = self.grammar.symbol_name(production.head_symbol);
        let mut body = Vec::new();
        for (position, symbol_id) in production.p_body_symbol_table.iter().enumerate() {
            if position == item.dot_position {
                body.push("·".to_string());
            }
            body.push(self.grammar.symbol_name(*symbol_id).to_string());
        }
        if item.dot_position == production.p_body_symbol_table.len() {
            body.push("·".to_string());
        }
        format!(
            "{head_name} -> {} [{}]",
            body.join(" "),
            item.item_category.name()
        )
    }

    /// 把一条产生式格式化为 `A -> α β` 形式。
    pub fn format_production(&self, production_id: ProductionId) -> String {
        let production = &self.grammar.p_production_table[production_id];
        let head_name = self.grammar.symbol_name(production.head_symbol);
        let body = production
            .p_body_symbol_table
            .iter()
            .map(|symbol_id| self.grammar.symbol_name(*symbol_id))
            .collect::<Vec<_>>()
            .join(" ");
        format!("{head_name} -> {body}")
    }
}

/// 构造增广文法 `S' -> S`。
///
/// 返回增广后的文法、增广开始产生式 ID 和原开始符 ID。
fn augment_grammar(grammar: &Grammar) -> (Grammar, ProductionId, SymbolId) {
    let original_root_symbol = grammar.root_symbol;
    let original_root_name = grammar.symbol_name(original_root_symbol).to_string();
    let mut augmented = grammar.clone();

    // 新开始符名称使用一个不存在的名字，避免与用户文法重名。
    let mut start_name = format!("{original_root_name}'");
    while augmented
        .p_grammar_symbol_table
        .iter()
        .any(|symbol| symbol.name() == start_name)
    {
        start_name.push('\'');
    }

    let augmented_start_symbol = augmented.p_grammar_symbol_table.len();
    augmented
        .p_grammar_symbol_table
        .push(GrammarSymbol::NonTerminal(NonTerminalSymbol {
            name: start_name,
            p_production_table: Vec::new(),
            num_of_production: 0,
            p_first_set: SymbolSet::new(),
            p_follow_set: SymbolSet::new(),
            p_dependent_set_in_follow: BTreeSet::new(),
        }));

    let start_production_id = augmented.p_production_table.len();
    augmented.p_production_table.push(Production {
        production_id: start_production_id,
        head_symbol: augmented_start_symbol,
        body_size: 1,
        p_body_symbol_table: vec![original_root_symbol],
        p_first_set: SymbolSet::new(),
    });

    match &mut augmented.p_grammar_symbol_table[augmented_start_symbol] {
        GrammarSymbol::NonTerminal(nonterminal) => {
            nonterminal.p_production_table.push(start_production_id);
            nonterminal.num_of_production += 1;
        }
        _ => unreachable!(),
    }

    augmented.root_symbol = augmented_start_symbol;
    (augmented, start_production_id, original_root_symbol)
}

/// 对应指导书中的 ActionCategory。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionType {
    /// 移入动作，ID 保存目标状态。
    Shift,
    /// 规约动作，ID 保存产生式 ID。
    Reduce,
    /// 按增广开始产生式接受输入。
    Accept,
}

impl ActionType {
    /// 返回 ACTION 表使用的单字符代号。
    pub fn symbol(self) -> &'static str {
        match self {
            ActionType::Shift => "s",
            ActionType::Reduce => "r",
            ActionType::Accept => "acc",
        }
    }
}

/// 对应指导书中的 ActionCell。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCell {
    /// ACTION 表的行：当前状态。
    pub state_id: ItemSetId,
    /// ACTION 表的列：向前看终结符。
    pub terminal_symbol_id: SymbolId,
    /// 该单元格的动作类型。
    pub action_type: ActionType,
    /// 移入时保存下一状态 ID；规约时保存产生式 ID；接受时为 0。
    pub id: usize,
}

/// 对应指导书中的 GotoCell。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GotoCell {
    /// GOTO 表的行：当前状态。
    pub state_id: ItemSetId,
    /// GOTO 表的列：非终结符。
    pub nonterminal_symbol_id: SymbolId,
    /// 遇到该非终结符后到达的状态。
    pub next_state_id: ItemSetId,
}

/// 一条 SLR(1) 冲突记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlrConflict {
    /// 发生冲突的状态。
    pub state_id: ItemSetId,
    /// 冲突所在的向前看终结符。
    pub terminal_symbol_id: SymbolId,
    /// 先写入该单元格的动作。
    pub existing_action: ActionCell,
    /// 后写入但无法共存的第二个动作。
    pub new_action: ActionCell,
}

/// SLR(1) 分析表及其冲突信息。
#[derive(Debug, Clone)]
pub struct SlrParseTable {
    /// ACTION 部分。
    pub p_action_cell_table: Vec<ActionCell>,
    /// GOTO 部分。
    pub p_goto_cell_table: Vec<GotoCell>,
    /// 同一个 ACTION 格出现多个动作时记录冲突。
    pub conflicts: Vec<SlrConflict>,
}

impl SlrParseTable {
    /// 没有 ACTION 冲突时，该文法才是 SLR(1) 文法。
    pub fn is_slr1(&self) -> bool {
        self.conflicts.is_empty()
    }

    /// 把 ACTION 格格式化为 `s5`、`r3` 或 `acc`。
    pub fn format_action(&self, action: &ActionCell) -> String {
        match action.action_type {
            ActionType::Accept => "acc".to_string(),
            ActionType::Shift => format!("{}{}", ActionType::Shift.symbol(), action.id),
            ActionType::Reduce => format!("{}{}", ActionType::Reduce.symbol(), action.id + 1),
        }
    }
}

/// 把一个 ACTION 动作插入表中，并记录冲突。
fn insert_action(
    action_map: &mut BTreeMap<(ItemSetId, SymbolId), ActionCell>,
    conflicts: &mut Vec<SlrConflict>,
    new_action: ActionCell,
) {
    let key = (new_action.state_id, new_action.terminal_symbol_id);
    match action_map.get(&key) {
        None => {
            action_map.insert(key, new_action);
        }
        Some(existing_action) => {
            let same_action = existing_action.action_type == new_action.action_type
                && existing_action.id == new_action.id;
            if !same_action {
                let conflict = SlrConflict {
                    state_id: new_action.state_id,
                    terminal_symbol_id: new_action.terminal_symbol_id,
                    existing_action: existing_action.clone(),
                    new_action,
                };
                if !conflicts.contains(&conflict) {
                    conflicts.push(conflict);
                }
            }
        }
    }
}

/// 构造一个用于验证 SLR(1) 冲突的歧义文法：
///
/// ```text
/// E -> E + E | id
/// ```
fn ambiguous_expression_grammar() -> Grammar {
    let mut builder = crate::grammar_analysis::GrammarBuilder::new();
    let expression = builder.add_nonterminal("E");
    let plus = builder.add_terminal("+", LexemeCategory::AddOp);
    let id = builder.add_terminal("id", LexemeCategory::Id);

    builder.set_root(expression);
    builder.add_production(expression, &[expression, plus, expression]);
    builder.add_production(expression, &[id]);
    builder.build()
}

/// `cargo run -- lr` 的演示入口。
///
/// 输出 LR(0) 项集、变迁、算术文法的 SLR(1) 判定和 ACTION/GOTO 表，
/// 最后用歧义表达式文法展示冲突检测。
pub fn run_demo() {
    run_demo_for(
        crate::grammar_analysis::arithmetic_expression_grammar(),
        "算术表达式文法",
        true,
    );
}

/// `cargo run -- lr tiny` 的演示入口。
pub fn run_tiny_demo() {
    run_demo_for(crate::grammar_analysis::tiny_grammar(), "TINY 文法", false);
}

fn run_demo_for(grammar: Grammar, title: &str, include_ambiguous_demo: bool) {
    let mut automaton = Lr0Automaton::build(&grammar);
    let parse_table = automaton.build_slr_table();

    println!("{title}：");
    println!(
        "原开始符：{}，开始状态：I{}",
        automaton
            .grammar
            .symbol_name(automaton.original_root_symbol),
        automaton.startup_item_set
    );
    println!(
        "增广开始产生式：{}",
        automaton.format_production(automaton.start_production_id)
    );
    println!(
        "LR(0) 项集族，共 {} 个状态：",
        automaton.p_item_set_table.len()
    );
    for item_set in &automaton.p_item_set_table {
        println!("I{}:", item_set.state_id);
        for item in &item_set.p_item_table {
            println!("  {}", automaton.format_item(item));
        }
    }

    println!();
    println!("LR(0) 变迁：");
    for edge in &automaton.p_edge_table {
        println!(
            "  I{} --{}--> I{}",
            edge.from_item_set,
            automaton.grammar.symbol_name(edge.driver_symbol),
            edge.to_item_set
        );
    }

    println!();
    println!(
        "{title}是否为 SLR(1)：{}",
        if parse_table.is_slr1() { "是" } else { "否" }
    );
    println!(
        "ACTION 表共 {} 项，GOTO 表共 {} 项。",
        parse_table.p_action_cell_table.len(),
        parse_table.p_goto_cell_table.len()
    );
    println!("ACTION 表：");
    for action in &parse_table.p_action_cell_table {
        println!(
            "  I{}[{}] = {}",
            action.state_id,
            automaton.grammar.symbol_name(action.terminal_symbol_id),
            parse_table.format_action(action)
        );
    }
    println!("GOTO 表：");
    for goto in &parse_table.p_goto_cell_table {
        println!(
            "  I{}[{}] = I{}",
            goto.state_id,
            automaton.grammar.symbol_name(goto.nonterminal_symbol_id),
            goto.next_state_id
        );
    }

    if !parse_table.conflicts.is_empty() {
        println!("冲突列表：");
        for conflict in &parse_table.conflicts {
            println!(
                "  状态 I{}，向前看符号 {}：{} 与 {} 冲突",
                conflict.state_id,
                automaton.grammar.symbol_name(conflict.terminal_symbol_id),
                parse_table.format_action(&conflict.existing_action),
                parse_table.format_action(&conflict.new_action)
            );
        }
    }

    if include_ambiguous_demo {
        let mut ambiguous = Lr0Automaton::build(&ambiguous_expression_grammar());
        let ambiguous_table = ambiguous.build_slr_table();
        println!();
        println!(
            "歧义文法 E -> E + E | id 的冲突数：{}",
            ambiguous_table.conflicts.len()
        );
        for conflict in &ambiguous_table.conflicts {
            println!(
                "  状态 I{}，向前看符号 {}：{} 与 {} 冲突",
                conflict.state_id,
                ambiguous.grammar.symbol_name(conflict.terminal_symbol_id),
                ambiguous_table.format_action(&conflict.existing_action),
                ambiguous_table.format_action(&conflict.new_action)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar_analysis::{GrammarBuilder, arithmetic_expression_grammar, tiny_grammar};

    /// 验证增广开始项目是唯一核心项，并验证闭包展开结果。
    #[test]
    fn closure_contains_start_item_and_expanded_productions() {
        let automaton = Lr0Automaton::build(&arithmetic_expression_grammar());
        let start = &automaton.p_item_set_table[automaton.startup_item_set];

        assert_eq!(start.p_item_table.len(), 7);
        assert_eq!(
            start
                .p_item_table
                .iter()
                .filter(|item| item.item_category == ItemCategory::Core)
                .count(),
            1
        );
        assert!(start.p_item_table.iter().any(|item| {
            item.production_id == automaton.start_production_id
                && item.dot_position == 0
                && item.item_category == ItemCategory::Core
        }));
    }

    /// 验证初始项集的驱动符集合。
    #[test]
    fn initial_state_enumerates_expected_drivers() {
        let automaton = Lr0Automaton::build(&arithmetic_expression_grammar());
        let actual: BTreeSet<&str> = automaton
            .p_edge_table
            .iter()
            .filter(|edge| edge.from_item_set == automaton.startup_item_set)
            .map(|edge| automaton.grammar.symbol_name(edge.driver_symbol))
            .collect();

        assert_eq!(actual, BTreeSet::from(["E", "T", "F", "(", "id"]));
    }

    /// 验证算术表达式文法得到标准的 12 个 LR(0) 状态。
    #[test]
    fn constructs_all_lr0_states_for_arithmetic_grammar() {
        let automaton = Lr0Automaton::build(&arithmetic_expression_grammar());

        assert_eq!(automaton.p_item_set_table.len(), 12);
        assert!(!automaton.p_edge_table.is_empty());
    }

    /// 验证算术表达式文法没有冲突，并存在 `$` 上的接受动作。
    #[test]
    fn arithmetic_grammar_is_slr1_and_has_accept_action() {
        let mut automaton = Lr0Automaton::build(&arithmetic_expression_grammar());
        let table = automaton.build_slr_table();

        assert!(table.is_slr1());
        assert!(table.p_action_cell_table.iter().any(|action| {
            action.action_type == ActionType::Accept
                && action.terminal_symbol_id == automaton.grammar.end_symbol
        }));
    }

    /// 验证歧义文法会在 `+` 上产生移入/规约冲突。
    #[test]
    fn ambiguous_grammar_reports_shift_reduce_conflict() {
        let mut automaton = Lr0Automaton::build(&ambiguous_expression_grammar());
        let table = automaton.build_slr_table();
        let plus_id = automaton
            .grammar
            .p_grammar_symbol_table
            .iter()
            .position(|symbol| symbol.name() == "+")
            .expect("the ambiguous grammar must contain +");

        assert!(!table.is_slr1());
        assert!(
            table
                .conflicts
                .iter()
                .any(|conflict| conflict.terminal_symbol_id == plus_id)
        );
    }

    /// 验证含空产生式的文法也能构造 LR(0) 项目和 SLR(1) 表。
    #[test]
    fn nullable_grammar_can_still_build_lr0_items() {
        let mut builder = GrammarBuilder::new();
        let start = builder.add_nonterminal("S");
        let a = builder.add_terminal("a", LexemeCategory::Id);
        let null_symbol = builder.null_symbol();
        builder.set_root(start);
        builder.add_production(start, &[a]);
        builder.add_production(start, &[null_symbol]);

        let mut automaton = Lr0Automaton::build(&builder.build());
        let table = automaton.build_slr_table();

        assert!(table.is_slr1());
        assert!(
            table
                .p_action_cell_table
                .iter()
                .any(|action| { action.action_type == ActionType::Reduce && action.id == 1 })
        );
    }

    #[test]
    fn tiny_grammar_builds_complete_slr_table() {
        let mut automaton = Lr0Automaton::build(&tiny_grammar());
        let table = automaton.build_slr_table();

        assert_eq!(automaton.p_item_set_table.len(), 50);
        assert!(table.is_slr1());
        assert_eq!(table.p_action_cell_table.len(), 257);
        assert_eq!(table.p_goto_cell_table.len(), 66);
        assert!(table.p_action_cell_table.iter().any(|action| {
            action.action_type == ActionType::Accept
                && action.terminal_symbol_id == automaton.grammar.end_symbol
        }));
    }
}
