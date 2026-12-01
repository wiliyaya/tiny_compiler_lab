use std::collections::BTreeSet;

use crate::test2::LexemeCategory;

/// 文法符在 `p_grammar_symbol_table` 中的下标。
pub type SymbolId = usize;
/// 产生式在 `p_production_table` 中的下标。
pub type ProductionId = usize;
/// FIRST/FOLLOW 集合中保存的是文法符 ID。
pub type SymbolSet = BTreeSet<SymbolId>;

/// 对应指导书中的 SymbolType。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolType {
    Terminal,
    NonTerminal,
    Null,
}

/// 对应指导书中的 TerminalSymbol。
#[derive(Debug, Clone)]
pub struct TerminalSymbol {
    /// 终结符在源代码或文法中的名称，例如 `id`、`+`、`$`。
    pub name: String,
    /// 该终结符对应的词法类别。FIRST/FOLLOW 计算暂时不需要读取它，
    /// 但保留它是为了与后续词法分析器和语法分析表衔接。
    #[allow(dead_code)]
    pub category: LexemeCategory,
}

/// 对应指导书中的 NonTerminalSymbol。
#[derive(Debug, Clone)]
pub struct NonTerminalSymbol {
    /// 非终结符名称，例如 `E`、`T`、`F`。
    pub name: String,
    /// 以该非终结符为头部的所有产生式 ID。
    pub p_production_table: Vec<ProductionId>,
    /// 以该非终结符为头部的产生式数量。
    pub num_of_production: usize,
    /// 该非终结符的 FIRST 集合。
    pub p_first_set: SymbolSet,
    /// 该非终结符的 FOLLOW 集合。
    pub p_follow_set: SymbolSet,
    /// FOLLOW 传播依赖：当产生式右部的后缀可空时，
    /// 当前非终结符需要继承其头部非终结符的 FOLLOW 集合。
    /// 如果产生式是 A -> α B β，并且 β 可以推出 ε，那么 B 的 FOLLOW 需要继承 A 的 FOLLOW。
    /// 代码不直接递归计算，而是把这个依赖记录在 B 的集合里，最后统一传播
    pub p_dependent_set_in_follow: BTreeSet<SymbolId>,
}

/// 对应指导书中的 GrammarSymbol。
///
/// Rust 不使用继承，因此用枚举统一表示终结符、非终结符和空串 ε。
#[derive(Debug, Clone)]
pub enum GrammarSymbol {
    /// 终结符，保存名称和词法类别。
    Terminal(TerminalSymbol),
    /// 非终结符，保存产生式列表以及 FIRST/FOLLOW 相关集合。
    NonTerminal(NonTerminalSymbol),
    /// 空串符号 ε。
    Null,
}

impl GrammarSymbol {
    /// 返回文法符名称；空串统一显示为 `ε`。
    pub fn name(&self) -> &str {
        match self {
            GrammarSymbol::Terminal(symbol) => &symbol.name,
            GrammarSymbol::NonTerminal(symbol) => &symbol.name,
            GrammarSymbol::Null => "ε",
        }
    }

    /// 返回文法符类别。
    pub fn symbol_type(&self) -> SymbolType {
        match self {
            GrammarSymbol::Terminal(_) => SymbolType::Terminal,
            GrammarSymbol::NonTerminal(_) => SymbolType::NonTerminal,
            GrammarSymbol::Null => SymbolType::Null,
        }
    }
}

/// 对应指导书中的 Production。
#[derive(Debug, Clone)]
pub struct Production {
    /// 产生式序号。
    pub production_id: ProductionId,
    /// 产生式头部的非终结符 ID。
    pub head_symbol: SymbolId,
    /// 产生式右部包含的文法符数量。
    ///
    /// 该字段是指导书要求的数据成员；当前三个 FIRST/FOLLOW 算法
    /// 通过 `p_body_symbol_table.len()` 获得长度，所以先保留该字段。
    #[allow(dead_code)]
    pub body_size: usize,
    /// 产生式右部的文法符序列，也就是 `pBodySymbolTable`。
    pub p_body_symbol_table: Vec<SymbolId>,
    /// 该产生式的 FIRST 集合。
    pub p_first_set: SymbolSet,
}

/// 一个完整文法及其全局符号表、产生式表。
#[derive(Debug, Clone)]
pub struct Grammar {
    /// 对应指导书中的 `pGrammarSymbolTable`。
    pub p_grammar_symbol_table: Vec<GrammarSymbol>,
    /// 对应所有非终结符的 `pProductionTable` 汇总。
    pub p_production_table: Vec<Production>,
    /// 文法开始符。
    pub root_symbol: SymbolId,
    /// 空串符号 ε 的 ID。
    pub null_symbol: SymbolId,
    /// 输入结束符 `$` 的 ID。
    pub end_symbol: SymbolId,
    // 文法不保存指针，而是保存“在全局表中的下标”
    //使用 ID 而不是引用，是为了避免 Rust 的自引用结构问题。产生式右部保存 SymbolId，通过 Grammar::symbol() 再查回真正的符号
}

impl Grammar {
    /// 按 ID 读取文法符。
    pub fn symbol(&self, symbol_id: SymbolId) -> &GrammarSymbol {
        &self.p_grammar_symbol_table[symbol_id]
    }

    /// 按 ID 读取文法符名称。
    pub fn symbol_name(&self, symbol_id: SymbolId) -> &str {
        self.symbol(symbol_id).name()
    }

    /// 判断一个文法符是否为非终结符。
    pub fn is_nonterminal(&self, symbol_id: SymbolId) -> bool {
        self.symbol(symbol_id).symbol_type() == SymbolType::NonTerminal
    }

    /// 判断一个文法符是否为终结符。
    pub fn is_terminal(&self, symbol_id: SymbolId) -> bool {
        self.symbol(symbol_id).symbol_type() == SymbolType::Terminal
    }

    /// 按 ID 读取非终结符结构；如果 ID 不是非终结符则触发断言。
    pub fn nonterminal(&self, symbol_id: SymbolId) -> &NonTerminalSymbol {
        match &self.p_grammar_symbol_table[symbol_id] {
            GrammarSymbol::NonTerminal(symbol) => symbol,
            _ => panic!("symbol {symbol_id} is not a nonterminal"),
        }
    }

    /// 返回所有非终结符的 ID，供遍历、测试和演示输出使用。
    pub fn nonterminal_ids(&self) -> Vec<SymbolId> {
        self.p_grammar_symbol_table
            .iter()
            .enumerate()
            .filter_map(|(symbol_id, symbol)| {
                matches!(symbol, GrammarSymbol::NonTerminal(_)).then_some(symbol_id)
            })
            .collect()
    }

    /// 一次性求解所有非终结符的 FIRST，并依据 FIRST 求解 FOLLOW。
    ///
    /// SLR(1) 分析表需要同时用到全部 FOLLOW 集合，因此提供这个批量入口。
    pub fn solve_all_first_and_follow(&mut self) {
        self.compute_all_nonterminal_first_sets();
        self.compute_all_nonterminal_follow_sets();
    }

    /// 求解一个产生式的 FIRST 集合。
    pub fn first_of_production(&mut self, production_id: ProductionId) -> SymbolSet {
        assert!(
            production_id < self.p_production_table.len(),
            "production id {production_id} is out of range"
        );
        assert_eq!(
            self.p_production_table[production_id].production_id,
            production_id
        );

        self.compute_all_nonterminal_first_sets();
        self.p_production_table[production_id].p_first_set.clone()
    }

    /// 求解一个非终结符的 FIRST 集合。
    pub fn first_of_nonterminal(&mut self, nonterminal_id: SymbolId) -> SymbolSet {
        self.nonterminal(nonterminal_id);
        self.compute_all_nonterminal_first_sets();
        self.nonterminal(nonterminal_id).p_first_set.clone()
    }

    /// 求解一个非终结符的 FOLLOW 集合。
    pub fn follow_of_nonterminal(&mut self, nonterminal_id: SymbolId) -> SymbolSet {
        self.nonterminal(nonterminal_id);
        self.compute_all_nonterminal_follow_sets();
        self.nonterminal(nonterminal_id).p_follow_set.clone()
    }

    /// 把文法符集合格式化为可读文本，例如 `{(, id}`。
    pub fn render_set(&self, symbols: &SymbolSet) -> String {
        let names: Vec<&str> = symbols
            .iter()
            .map(|symbol_id| self.symbol_name(*symbol_id))
            .collect();
        format!("{{{}}}", names.join(", "))
    }

    /// 获取可变的非终结符结构，供 FIRST/FOLLOW 不动点算法更新集合。
    fn nonterminal_mut(&mut self, symbol_id: SymbolId) -> &mut NonTerminalSymbol {
        match &mut self.p_grammar_symbol_table[symbol_id] {
            GrammarSymbol::NonTerminal(symbol) => symbol,
            _ => panic!("symbol {symbol_id} is not a nonterminal"),
        }
    }

    /// 用不动点算法反复合并各产生式右部的 FIRST 集合，
    /// 直到所有非终结符的 FIRST 集合都不再变化。
    fn compute_all_nonterminal_first_sets(&mut self) {
        for symbol in &mut self.p_grammar_symbol_table {
            if let GrammarSymbol::NonTerminal(nonterminal) = symbol {
                nonterminal.p_first_set.clear();
            }
        }

        loop {
            let mut changed = false;

            for nonterminal_id in 0..self.p_grammar_symbol_table.len() {
                let production_ids = match &self.p_grammar_symbol_table[nonterminal_id] {
                    GrammarSymbol::NonTerminal(nonterminal) => {
                        nonterminal.p_production_table.clone()
                    }
                    _ => continue,
                };

                for production_id in production_ids {
                    let body = self.p_production_table[production_id]
                        .p_body_symbol_table
                        .clone();
                    let production_first = self.first_of_symbol_sequence(&body);
                    let nonterminal = self.nonterminal_mut(nonterminal_id);

                    if insert_all(&mut nonterminal.p_first_set, &production_first) {
                        changed = true;
                    }
                }
            }

            if !changed {
                break;
            }
        }

        for production_id in 0..self.p_production_table.len() {
            let body = self.p_production_table[production_id]
                .p_body_symbol_table
                .clone();
            let first = self.first_of_symbol_sequence(&body);
            self.p_production_table[production_id].p_first_set = first;
        }
    }

    /// 求解一个文法符序列的 FIRST。
    ///
    /// 算法从左向右扫描：
    /// 1. 遇到终结符就加入结果并停止；
    /// 2. 遇到非终结符就合并它的 FIRST；
    /// 3. 只有当前缀都可以推出 ε 时，才继续扫描后面的符号；
    /// 4. 全部符号都可空时，把 ε 加入结果。
    fn first_of_symbol_sequence(&self, symbols: &[SymbolId]) -> SymbolSet {
        let mut result = SymbolSet::new();
        let mut all_nullable = true;

        for symbol_id in symbols {
            match &self.p_grammar_symbol_table[*symbol_id] {
                GrammarSymbol::Terminal(_) => {
                    result.insert(*symbol_id);
                    all_nullable = false;
                    break;
                }
                GrammarSymbol::NonTerminal(nonterminal) => {
                    for terminal_id in &nonterminal.p_first_set {
                        if *terminal_id != self.null_symbol {
                            result.insert(*terminal_id);
                        }
                    }

                    if !nonterminal.p_first_set.contains(&self.null_symbol) {
                        all_nullable = false;
                        break;
                    }
                }
                GrammarSymbol::Null => {}
            }
        }

        if all_nullable {
            result.insert(self.null_symbol);
        }

        result
    }

    /// 求解所有非终结符的 FOLLOW。
    ///
    /// 第一步记录直接加入的终结符和可空后缀造成的 FOLLOW 依赖；
    /// 第二步沿 `p_dependent_set_in_follow` 反复传播，直到不再变化。
    fn compute_all_nonterminal_follow_sets(&mut self) {
        self.compute_all_nonterminal_first_sets();

        for symbol in &mut self.p_grammar_symbol_table {
            if let GrammarSymbol::NonTerminal(nonterminal) = symbol {
                nonterminal.p_follow_set.clear();
                nonterminal.p_dependent_set_in_follow.clear();
            }
        }

        let root_symbol = self.root_symbol;
        let end_symbol = self.end_symbol;
        self.nonterminal_mut(root_symbol)
            .p_follow_set
            .insert(end_symbol);

        // 先找出产生式右部各非终结符的直接 FOLLOW 符号，
        // 并记录“当后缀可空时，需要继承头部 FOLLOW”的依赖关系。
        let productions: Vec<(SymbolId, Vec<SymbolId>)> = self
            .p_production_table
            .iter()
            .map(|production| {
                (
                    production.head_symbol,
                    production.p_body_symbol_table.clone(),
                )
            })
            .collect();

        for (head_symbol, body) in productions {
            for (position, symbol_id) in body.iter().enumerate() {
                if !self.is_nonterminal(*symbol_id) {
                    continue;
                }

                let suffix_first = self.first_of_symbol_sequence(&body[position + 1..]);
                let suffix_is_nullable = suffix_first.contains(&self.null_symbol);
                let direct_follow: SymbolSet = suffix_first
                    .iter()
                    .copied()
                    .filter(|terminal_id| *terminal_id != self.null_symbol)
                    .collect();
                let nonterminal = self.nonterminal_mut(*symbol_id);
                insert_all(&mut nonterminal.p_follow_set, &direct_follow);

                if suffix_is_nullable {
                    nonterminal.p_dependent_set_in_follow.insert(head_symbol);
                }
            }
        }

        // 沿 pDependentSetInFollow 传播 FOLLOW 集合，直到不动点。
        loop {
            let mut changed = false;

            for nonterminal_id in 0..self.p_grammar_symbol_table.len() {
                let dependent_set = match &self.p_grammar_symbol_table[nonterminal_id] {
                    GrammarSymbol::NonTerminal(nonterminal) => {
                        nonterminal.p_dependent_set_in_follow.clone()
                    }
                    _ => continue,
                };

                let mut inherited_follow = SymbolSet::new();
                for dependent_id in dependent_set {
                    inherited_follow
                        .extend(self.nonterminal(dependent_id).p_follow_set.iter().copied());
                }

                let nonterminal = self.nonterminal_mut(nonterminal_id);
                if insert_all(&mut nonterminal.p_follow_set, &inherited_follow) {
                    changed = true;
                }
            }

            if !changed {
                break;
            }
        }
    }
}

/// 把 `source` 中的元素并入 `target`，返回集合是否发生变化。
fn insert_all(target: &mut SymbolSet, source: &SymbolSet) -> bool {
    let mut changed = false;
    for symbol_id in source {
        changed |= target.insert(*symbol_id);
    }
    changed
}

/// 用于逐步录入文法符和产生式的构建器。
///
/// 它避免手工拼接 `Vec`，也让测试和其他实验模块复用同一套文法。
#[derive(Debug, Clone)]
pub struct GrammarBuilder {
    /// 所有已录入的文法符。
    symbols: Vec<GrammarSymbol>,
    /// 所有已录入的产生式。
    productions: Vec<Production>,
    /// 文法开始符，必须由 `set_root` 设置。
    root_symbol: Option<SymbolId>,
    /// 空串符号的 ID，固定为 0。
    null_symbol: SymbolId,
    /// 输入结束符 `$` 的 ID，固定为 1。
    end_symbol: SymbolId,
}

impl GrammarBuilder {
    /// 创建空文法；构造时自动加入 ε 和结束符 `$`。
    pub fn new() -> Self {
        let symbols = vec![
            GrammarSymbol::Null,
            GrammarSymbol::Terminal(TerminalSymbol {
                name: "$".to_string(),
                category: LexemeCategory::None,
            }),
        ];

        Self {
            symbols,
            productions: Vec::new(),
            root_symbol: None,
            null_symbol: 0,
            end_symbol: 1,
        }
    }

    /// 返回空串符号的 ID，便于录入 `A -> ε` 形式的产生式。
    #[allow(dead_code)]
    pub fn null_symbol(&self) -> SymbolId {
        self.null_symbol
    }

    /// 添加终结符；同名终结符已经存在时直接复用其 ID。
    pub fn add_terminal(&mut self, name: &str, category: LexemeCategory) -> SymbolId {
        if let Some(symbol_id) = self.find_symbol(name) {
            assert!(
                matches!(self.symbols[symbol_id], GrammarSymbol::Terminal(_)),
                "{name} already exists and is not a terminal"
            );
            return symbol_id;
        }

        let symbol_id = self.symbols.len();
        self.symbols.push(GrammarSymbol::Terminal(TerminalSymbol {
            name: name.to_string(),
            category,
        }));
        symbol_id
    }

    /// 添加非终结符；同名非终结符已经存在时直接复用其 ID。
    pub fn add_nonterminal(&mut self, name: &str) -> SymbolId {
        if let Some(symbol_id) = self.find_symbol(name) {
            assert!(
                matches!(self.symbols[symbol_id], GrammarSymbol::NonTerminal(_)),
                "{name} already exists and is not a nonterminal"
            );
            return symbol_id;
        }

        let symbol_id = self.symbols.len();
        self.symbols
            .push(GrammarSymbol::NonTerminal(NonTerminalSymbol {
                name: name.to_string(),
                p_production_table: Vec::new(),
                num_of_production: 0,
                p_first_set: SymbolSet::new(),
                p_follow_set: SymbolSet::new(),
                p_dependent_set_in_follow: BTreeSet::new(),
            }));
        symbol_id
    }

    /// 设置文法开始符。
    pub fn set_root(&mut self, root_symbol: SymbolId) {
        assert!(
            matches!(self.symbols[root_symbol], GrammarSymbol::NonTerminal(_)),
            "the root symbol must be a nonterminal"
        );
        self.root_symbol = Some(root_symbol);
    }

    /// 添加一条产生式，并把它登记到头部非终结符的 `p_production_table`。
    pub fn add_production(&mut self, head_symbol: SymbolId, body: &[SymbolId]) -> ProductionId {
        assert!(
            matches!(self.symbols[head_symbol], GrammarSymbol::NonTerminal(_)),
            "production head must be a nonterminal"
        );
        assert!(
            body.iter().all(|symbol_id| *symbol_id < self.symbols.len()),
            "production body contains an unknown symbol"
        );

        let production_id = self.productions.len();
        self.productions.push(Production {
            production_id,
            head_symbol,
            body_size: body.len(),
            p_body_symbol_table: body.to_vec(),
            p_first_set: SymbolSet::new(),
        });

        match &mut self.symbols[head_symbol] {
            GrammarSymbol::NonTerminal(nonterminal) => {
                nonterminal.p_production_table.push(production_id);
                nonterminal.num_of_production += 1;
            }
            _ => unreachable!(),
        }

        production_id
    }

    /// 完成构建并返回不可变的 `Grammar`。
    pub fn build(self) -> Grammar {
        let root_symbol = self.root_symbol.expect("root symbol has not been set");

        Grammar {
            p_grammar_symbol_table: self.symbols,
            p_production_table: self.productions,
            root_symbol,
            null_symbol: self.null_symbol,
            end_symbol: self.end_symbol,
        }
    }

    /// 按名称查找已存在的文法符。
    fn find_symbol(&self, name: &str) -> Option<SymbolId> {
        self.symbols.iter().position(|symbol| symbol.name() == name)
    }
}

impl Default for GrammarBuilder {
    /// 默认构造与 `GrammarBuilder::new()` 等价。
    fn default() -> Self {
        Self::new()
    }
}

/// 构造实验二使用的算术表达式文法：
///
/// ```text
/// E -> E + T | T
/// T -> T * F | F
/// F -> ( E ) | id
/// ```
///
/// 该文法包含左递归，适合验证 FIRST、FOLLOW 和 LR(0) 自动机。
pub fn arithmetic_expression_grammar() -> Grammar {
    let mut builder = GrammarBuilder::new();
    let expression = builder.add_nonterminal("E");
    let term = builder.add_nonterminal("T");
    let factor = builder.add_nonterminal("F");
    let plus = builder.add_terminal("+", LexemeCategory::AddOp);
    let star = builder.add_terminal("*", LexemeCategory::MulOp);
    let left_paren = builder.add_terminal("(", LexemeCategory::Delimiter);
    let right_paren = builder.add_terminal(")", LexemeCategory::Delimiter);
    let id = builder.add_terminal("id", LexemeCategory::Id);

    builder.set_root(expression);
    builder.add_production(expression, &[expression, plus, term]);
    builder.add_production(expression, &[term]);
    builder.add_production(term, &[term, star, factor]);
    builder.add_production(term, &[factor]);
    builder.add_production(factor, &[left_paren, expression, right_paren]);
    builder.add_production(factor, &[id]);

    builder.build()
}

/// 构造 TINY 语言的上下文无关文法。
///
/// 该文法覆盖实验二第 3 题需要的 TINY 语句结构：
/// 语句序列、if、repeat、赋值、read、write，以及带运算优先级的表达式。
/// 非终结符名称保留连字符，便于分析表输出与课程文法表示对应。
pub fn tiny_grammar() -> Grammar {
    let mut builder = GrammarBuilder::new();

    let program = builder.add_nonterminal("program");
    let stmt_sequence = builder.add_nonterminal("stmt-sequence");
    let stmt = builder.add_nonterminal("stmt");
    let if_stmt = builder.add_nonterminal("if-stmt");
    let repeat_stmt = builder.add_nonterminal("repeat-stmt");
    let assign_stmt = builder.add_nonterminal("assign-stmt");
    let read_stmt = builder.add_nonterminal("read-stmt");
    let write_stmt = builder.add_nonterminal("write-stmt");
    let exp = builder.add_nonterminal("exp");
    let comparison_op = builder.add_nonterminal("comparison-op");
    let simple_exp = builder.add_nonterminal("simple-exp");
    let addop = builder.add_nonterminal("addop");
    let term = builder.add_nonterminal("term");
    let mulop = builder.add_nonterminal("mulop");
    let factor = builder.add_nonterminal("factor");

    let if_keyword = builder.add_terminal("if", LexemeCategory::Keyword);
    let then_keyword = builder.add_terminal("then", LexemeCategory::Keyword);
    let else_keyword = builder.add_terminal("else", LexemeCategory::Keyword);
    let end_keyword = builder.add_terminal("end", LexemeCategory::Keyword);
    let repeat_keyword = builder.add_terminal("repeat", LexemeCategory::Keyword);
    let until_keyword = builder.add_terminal("until", LexemeCategory::Keyword);
    let read_keyword = builder.add_terminal("read", LexemeCategory::Keyword);
    let write_keyword = builder.add_terminal("write", LexemeCategory::Keyword);
    let identifier = builder.add_terminal("id", LexemeCategory::Id);
    let number = builder.add_terminal("number", LexemeCategory::Number);
    let assign = builder.add_terminal(":=", LexemeCategory::Assign);
    let less = builder.add_terminal("<", LexemeCategory::RelOp);
    let equal = builder.add_terminal("=", LexemeCategory::RelOp);
    let plus = builder.add_terminal("+", LexemeCategory::AddOp);
    let minus = builder.add_terminal("-", LexemeCategory::AddOp);
    let multiply = builder.add_terminal("*", LexemeCategory::MulOp);
    let divide = builder.add_terminal("/", LexemeCategory::MulOp);
    let left_paren = builder.add_terminal("(", LexemeCategory::Delimiter);
    let right_paren = builder.add_terminal(")", LexemeCategory::Delimiter);
    let semicolon = builder.add_terminal(";", LexemeCategory::Delimiter);

    builder.set_root(program);

    // program 和语句序列
    builder.add_production(program, &[stmt_sequence]);
    builder.add_production(stmt_sequence, &[stmt_sequence, semicolon, stmt]);
    builder.add_production(stmt_sequence, &[stmt]);

    // 各类语句
    builder.add_production(stmt, &[if_stmt]);
    builder.add_production(stmt, &[repeat_stmt]);
    builder.add_production(stmt, &[assign_stmt]);
    builder.add_production(stmt, &[read_stmt]);
    builder.add_production(stmt, &[write_stmt]);

    builder.add_production(
        if_stmt,
        &[if_keyword, exp, then_keyword, stmt_sequence, end_keyword],
    );
    builder.add_production(
        if_stmt,
        &[
            if_keyword,
            exp,
            then_keyword,
            stmt_sequence,
            else_keyword,
            stmt_sequence,
            end_keyword,
        ],
    );
    builder.add_production(
        repeat_stmt,
        &[repeat_keyword, stmt_sequence, until_keyword, exp],
    );
    builder.add_production(assign_stmt, &[identifier, assign, exp]);
    builder.add_production(read_stmt, &[read_keyword, identifier]);
    builder.add_production(write_stmt, &[write_keyword, exp]);

    // 表达式优先级：exp > simple-exp > term > factor
    builder.add_production(exp, &[simple_exp, comparison_op, simple_exp]);
    builder.add_production(exp, &[simple_exp]);
    builder.add_production(comparison_op, &[less]);
    builder.add_production(comparison_op, &[equal]);
    builder.add_production(simple_exp, &[simple_exp, addop, term]);
    builder.add_production(simple_exp, &[term]);
    builder.add_production(addop, &[plus]);
    builder.add_production(addop, &[minus]);
    builder.add_production(term, &[term, mulop, factor]);
    builder.add_production(term, &[factor]);
    builder.add_production(mulop, &[multiply]);
    builder.add_production(mulop, &[divide]);
    builder.add_production(factor, &[left_paren, exp, right_paren]);
    builder.add_production(factor, &[number]);
    builder.add_production(factor, &[identifier]);

    builder.build()
}

/// `cargo run -- grammar` 的演示入口。
///
/// 输出算术表达式文法中每个非终结符的 FIRST/FOLLOW，
/// 以及每条产生式的 FIRST。
pub fn run_demo() {
    run_demo_for(arithmetic_expression_grammar(), "算术表达式文法");
}

/// `cargo run -- grammar tiny` 的演示入口。
pub fn run_tiny_demo() {
    run_demo_for(tiny_grammar(), "TINY 文法");
}

fn run_demo_for(mut grammar: Grammar, title: &str) {
    println!("{title}的 FIRST 与 FOLLOW：");
    for nonterminal_id in grammar.nonterminal_ids() {
        let name = grammar.symbol_name(nonterminal_id).to_string();
        let first = grammar.first_of_nonterminal(nonterminal_id);
        let follow = grammar.follow_of_nonterminal(nonterminal_id);
        println!("FIRST({name}) = {}", grammar.render_set(&first));
        println!("FOLLOW({name}) = {}", grammar.render_set(&follow));
    }

    println!();
    println!("产生式的 FIRST：");
    for production_id in 0..grammar.p_production_table.len() {
        let (head_name, body) = {
            let production = &grammar.p_production_table[production_id];
            let head_name = grammar.symbol_name(production.head_symbol).to_string();
            let body = production
                .p_body_symbol_table
                .iter()
                .map(|symbol_id| grammar.symbol_name(*symbol_id))
                .collect::<Vec<_>>()
                .join(" ");
            (head_name, body)
        };
        let first = grammar.first_of_production(production_id);
        println!(
            "{:>2}. {head_name} -> {body:<12} FIRST = {}",
            production_id + 1,
            grammar.render_set(&first)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 把符号 ID 集合转换为便于断言的名称集合。
    fn set_names(grammar: &Grammar, symbols: &SymbolSet) -> BTreeSet<String> {
        symbols
            .iter()
            .map(|symbol_id| grammar.symbol_name(*symbol_id).to_string())
            .collect()
    }

    /// 把字符串切片转换为期望的集合类型。
    fn expectation(values: &[&str]) -> BTreeSet<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    /// 构造第一题测试共用的算术表达式文法。
    fn arithmetic_grammar() -> (Grammar, SymbolId, SymbolId, SymbolId, ProductionId) {
        let mut builder = GrammarBuilder::new();
        let expression = builder.add_nonterminal("E");
        let term = builder.add_nonterminal("T");
        let factor = builder.add_nonterminal("F");
        let plus = builder.add_terminal("+", LexemeCategory::AddOp);
        let star = builder.add_terminal("*", LexemeCategory::MulOp);
        let left_paren = builder.add_terminal("(", LexemeCategory::Delimiter);
        let right_paren = builder.add_terminal(")", LexemeCategory::Delimiter);
        let id = builder.add_terminal("id", LexemeCategory::Id);

        builder.set_root(expression);
        let first_production = builder.add_production(expression, &[expression, plus, term]);
        builder.add_production(expression, &[term]);
        builder.add_production(term, &[term, star, factor]);
        builder.add_production(term, &[factor]);
        builder.add_production(factor, &[left_paren, expression, right_paren]);
        builder.add_production(factor, &[id]);

        (builder.build(), expression, term, factor, first_production)
    }

    /// 构造包含空产生式和可空后缀的文法。
    fn nullable_grammar() -> (Grammar, SymbolId, SymbolId, SymbolId) {
        let mut builder = GrammarBuilder::new();
        let start = builder.add_nonterminal("S");
        let first = builder.add_nonterminal("A");
        let second = builder.add_nonterminal("B");
        let a = builder.add_terminal("a", LexemeCategory::Id);
        let b = builder.add_terminal("b", LexemeCategory::Id);
        let null_symbol = builder.null_symbol();

        builder.set_root(start);
        builder.add_production(start, &[first, second]);
        builder.add_production(first, &[a]);
        builder.add_production(first, &[null_symbol]);
        builder.add_production(second, &[b]);
        builder.add_production(second, &[null_symbol]);

        (builder.build(), start, first, second)
    }

    /// 验证左递归产生式的 FIRST 计算。
    #[test]
    fn computes_production_first_for_left_recursive_grammar() {
        let (mut grammar, _, _, _, production_id) = arithmetic_grammar();

        let first = grammar.first_of_production(production_id);

        assert_eq!(set_names(&grammar, &first), expectation(&["(", "id"]));
    }

    /// 验证 E、T、F 三个非终结符的 FIRST 计算。
    #[test]
    fn computes_nonterminal_first_for_left_recursive_grammar() {
        let (mut grammar, expression, term, factor, _) = arithmetic_grammar();

        for nonterminal_id in [expression, term, factor] {
            let first = grammar.first_of_nonterminal(nonterminal_id);
            assert_eq!(set_names(&grammar, &first), expectation(&["(", "id"]));
        }
    }

    /// 验证算术表达式文法的 FOLLOW 计算。
    #[test]
    fn computes_follow_for_arithmetic_grammar() {
        let (mut grammar, expression, term, factor, _) = arithmetic_grammar();

        let expression_follow = grammar.follow_of_nonterminal(expression);
        let term_follow = grammar.follow_of_nonterminal(term);
        let factor_follow = grammar.follow_of_nonterminal(factor);

        assert_eq!(
            set_names(&grammar, &expression_follow),
            expectation(&["+", ")", "$"])
        );
        assert_eq!(
            set_names(&grammar, &term_follow),
            expectation(&["*", "+", ")", "$"])
        );
        assert_eq!(
            set_names(&grammar, &factor_follow),
            expectation(&["*", "+", ")", "$"])
        );
    }

    /// 验证可空后缀会把头部 FOLLOW 传播到当前非终结符。
    #[test]
    fn nullable_suffixes_are_propagated_into_follow_sets() {
        let (mut grammar, start, first, second) = nullable_grammar();

        let start_first = grammar.first_of_nonterminal(start);
        let first_first = grammar.first_of_nonterminal(first);
        let first_follow = grammar.follow_of_nonterminal(first);
        let second_follow = grammar.follow_of_nonterminal(second);

        assert_eq!(
            set_names(&grammar, &start_first),
            expectation(&["a", "b", "ε"])
        );
        assert_eq!(set_names(&grammar, &first_first), expectation(&["a", "ε"]));
        assert_eq!(set_names(&grammar, &first_follow), expectation(&["b", "$"]));
        assert_eq!(set_names(&grammar, &second_follow), expectation(&["$"]));
    }

    #[test]
    fn tiny_grammar_has_expected_start_sets() {
        let mut grammar = tiny_grammar();
        let program = grammar
            .p_grammar_symbol_table
            .iter()
            .position(|symbol| symbol.name() == "program")
            .expect("TINY grammar must contain the program start symbol");

        let first = grammar.first_of_nonterminal(program);
        let follow = grammar.follow_of_nonterminal(program);

        assert_eq!(grammar.p_production_table.len(), 29);
        assert_eq!(
            set_names(&grammar, &first),
            expectation(&["if", "repeat", "read", "write", "id"])
        );
        assert_eq!(set_names(&grammar, &follow), expectation(&["$"]));
    }
}
