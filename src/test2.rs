#![allow(non_snake_case)]

// 1. 枚举类型定义（对应文档中的 DriverType, StateType 等）[cite: 1]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DriverType {
    Null,    // 空字符 (ε)
    Char,    // 字符
    CharSet, // 字符集
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateType {
    Match,   // 结束/匹配状态
    Unmatch, // 普通状态
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexemeCategory {
    None,
    Whitespace,
    Comment,
    Delimiter,
    MulOp,
    AddOp,
    RelOp,
    Assign,
    Number,
    Id,
    Keyword,
}

impl LexemeCategory {
    /// 一个DFA状态可能同时包含多个NFA接受状态。
    /// 此时选择优先级最高的类别，保证词法分析结果稳定。
    pub fn priority(self) -> u8 {
        match self {
            LexemeCategory::None => 0,
            LexemeCategory::Whitespace => 1,
            LexemeCategory::Comment => 2,
            LexemeCategory::Delimiter => 3,
            LexemeCategory::MulOp => 4,
            LexemeCategory::AddOp => 5,
            LexemeCategory::RelOp => 6,
            LexemeCategory::Assign => 7,
            LexemeCategory::Number => 8,
            LexemeCategory::Id => 9,
            LexemeCategory::Keyword => 10,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            LexemeCategory::None => "NONE",
            LexemeCategory::Whitespace => "SPACE",
            LexemeCategory::Comment => "COMMENT",
            LexemeCategory::Delimiter => "DELIMITER",
            LexemeCategory::MulOp => "MULOP",
            LexemeCategory::AddOp => "ADDOP",
            LexemeCategory::RelOp => "RELOP",
            LexemeCategory::Assign => "ASSIGN",
            LexemeCategory::Number => "NUMBER",
            LexemeCategory::Id => "ID",
            LexemeCategory::Keyword => "KEYWORD",
        }
    }
}

// 2. 结构体定义（对应文档中的 State, Edge, Graph）[cite: 1]
#[derive(Debug, Clone)]
pub struct State {
    pub state_id: i32,
    pub state_type: StateType,
    pub category: LexemeCategory,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from_state: i32,
    pub next_state: i32,
    pub driver_id: i32,
    pub driver_type: DriverType,
}

#[derive(Debug, Clone)]
pub struct Graph {
    pub graph_id: i32,
    pub num_of_states: i32,
    pub edge_table: Vec<Edge>, // 对应 List <Edge *>每个状态通过什么输入到达哪个状态
    pub state_table: Vec<State>, // 对应 List <State *>每个状态是什么类型，接受哪个词法类别
}

/// 针对一个字符或字符集创建基础 NFA
pub fn generate_basic_nfa(driver_type: DriverType, driver_id: i32, graph_id: i32) -> Graph {
    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 1. 基本特征：只包含两个状态（0状态和1状态）
    let state0 = State {
        state_id: 0,
        state_type: StateType::Unmatch, // 其他状态的 type 属性值为 UNMATCH
        category: LexemeCategory::None,
    };

    let state1 = State {
        state_id: 1,
        state_type: StateType::Match,   // 结束状态的 type 属性值为 MATCH
        category: LexemeCategory::None, // 初始时词类别为空
    };

    // 后续组合运算和子集构造需要通过state_table识别初态与终态。
    state_table.push(state0);
    state_table.push(state1);

    // 2. 创建一条从状态 0 指向状态 1 的驱动边[cite: 1]
    let edge = Edge {
        from_state: 0,
        next_state: 1,
        driver_id,
        driver_type,
    };
    edge_table.push(edge);

    // 3. 构造并返回 Graph 对象
    Graph {
        graph_id,
        num_of_states: 2, // 固定为 2 个状态[cite: 1]
        edge_table,
        state_table,
    }
}

/// 3. NFA 的并运算函数：pNFA1 | pNFA2
pub fn union_nfa(pNFA1: &Graph, pNFA2: &Graph, new_graph_id: i32) -> Graph {
    let states1 = pNFA1.num_of_states;
    let states2 = pNFA2.num_of_states;

    // 计算状态 ID 的偏移量
    let offset1 = 1; // 新全局起点占用 0，pNFA1 从 1 开始
    let offset2 = 1 + states1; // pNFA2 在 pNFA1 之后
    let new_end_state_id = 1 + states1 + states2; // 新的全局终点 ID
    let total_states = new_end_state_id + 1;

    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 第一步：创建新的全局起始状态 (ID = 0, UNMATCH)
    state_table.push(State {
        state_id: 0,
        state_type: StateType::Unmatch,
        category: LexemeCategory::None,
    });

    // 第二步：通过两条空边 (NULL) 分别连向两个子 NFA 的原起点
    edge_table.push(Edge {
        from_state: 0,
        next_state: offset1,
        driver_id: 0,
        driver_type: DriverType::Null,
    });
    edge_table.push(Edge {
        from_state: 0,
        next_state: offset2,
        driver_id: 0,
        driver_type: DriverType::Null,
    });

    // 第三步：拷贝并调整 pNFA1 的所有状态和边
    for s in &pNFA1.state_table {
        // 原先的 MATCH 状态降级为 UNMATCH，因为它们不再是整个大图的终点
        let s_type = if s.state_type == StateType::Match {
            StateType::Unmatch
        } else {
            s.state_type
        };
        let new_id = s.state_id + offset1;

        state_table.push(State {
            state_id: new_id,
            state_type: s_type,
            category: s.category,
        });

        // 如果原先是终态，从它引出一条空边连向最终的新终点
        if s.state_type == StateType::Match {
            edge_table.push(Edge {
                from_state: new_id,
                next_state: new_end_state_id,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }
    for e in &pNFA1.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + offset1,
            next_state: e.next_state + offset1,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    // 第四步：拷贝并调整 pNFA2 的所有状态和边（逻辑同上）
    for s in &pNFA2.state_table {
        let s_type = if s.state_type == StateType::Match {
            StateType::Unmatch
        } else {
            s.state_type
        };
        let new_id = s.state_id + offset2;

        state_table.push(State {
            state_id: new_id,
            state_type: s_type,
            category: s.category,
        });

        if s.state_type == StateType::Match {
            edge_table.push(Edge {
                from_state: new_id,
                next_state: new_end_state_id,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }
    for e in &pNFA2.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + offset2,
            next_state: e.next_state + offset2,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    // 第五步：创建新的全局结束状态 (MATCH)
    state_table.push(State {
        state_id: new_end_state_id,
        state_type: StateType::Match,
        category: LexemeCategory::None,
    });

    // 返回组装好的新图
    Graph {
        graph_id: new_graph_id,
        num_of_states: total_states,
        edge_table,
        state_table,
    }
}

/// 3. 连接运算 (Product / Concatenation): pNFA1 后面紧接着 pNFA2
pub fn product(pNFA1: &Graph, pNFA2: &Graph, new_graph_id: i32) -> Graph {
    let states1 = pNFA1.num_of_states;
    let states2 = pNFA2.num_of_states;
    let total_states = states1 + states2;

    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 拷贝 pNFA1 的状态与边
    // 原 pNFA1 的终态（Match）需要降级为普通状态（Unmatch），
    // 并且从这些原终态引出一束空边（Null）连接到 pNFA2 的起始状态（即偏移量 states1）
    for s in &pNFA1.state_table {
        let is_match = s.state_type == StateType::Match;
        state_table.push(State {
            state_id: s.state_id,
            state_type: if is_match {
                StateType::Unmatch
            } else {
                s.state_type
            },
            category: s.category,
        });

        if is_match {
            edge_table.push(Edge {
                from_state: s.state_id,
                next_state: states1, // pNFA2 的起始状态在合并后的偏移量
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }
    for e in &pNFA1.edge_table {
        edge_table.push(e.clone());
    }

    // 拷贝 pNFA2 的状态和边（状态 ID 整体平移 states1）
    for s in &pNFA2.state_table {
        state_table.push(State {
            state_id: s.state_id + states1,
            state_type: s.state_type, // pNFA2 的终态保持 Match
            category: s.category,
        });
    }
    for e in &pNFA2.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + states1,
            next_state: e.next_state + states1,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    Graph {
        graph_id: new_graph_id,
        num_of_states: total_states,
        edge_table,
        state_table,
    }
}

/// 4. 闭包运算 (Kleene Closure / Star / *): 零次或多次匹配
pub fn closure(pNFA: &Graph, new_graph_id: i32) -> Graph {
    let old_states = pNFA.num_of_states;
    let new_start = 0;
    let new_end = old_states + 1;
    let total_states = old_states + 2;

    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 创建新的全局起始状态 (Unmatch)
    state_table.push(State {
        state_id: new_start,
        state_type: StateType::Unmatch,
        category: LexemeCategory::None,
    });

    // 拷贝原 NFA 的状态（ID 全部 +1 偏移）
    for s in &pNFA.state_table {
        let is_match = s.state_type == StateType::Match;
        let new_id = s.state_id + 1;

        state_table.push(State {
            state_id: new_id,
            state_type: if is_match {
                StateType::Unmatch
            } else {
                s.state_type
            },
            category: s.category,
        });

        if is_match {
            // 原终态可以跳回原起点（继续循环），也可以跳向新终点
            edge_table.push(Edge {
                from_state: new_id,
                next_state: 1, // 原 NFA 的起始状态偏移后为 1
                driver_id: 0,
                driver_type: DriverType::Null,
            });
            edge_table.push(Edge {
                from_state: new_id,
                next_state: new_end,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }

    // 拷贝原 NFA 的边（ID 全部 +1 偏移）
    for e in &pNFA.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + 1,
            next_state: e.next_state + 1,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    // 新起点到原起点、新起点到新终点（允许 0 次直接跳过）的空边
    edge_table.push(Edge {
        from_state: new_start,
        next_state: 1,
        driver_id: 0,
        driver_type: DriverType::Null,
    });
    edge_table.push(Edge {
        from_state: new_start,
        next_state: new_end,
        driver_id: 0,
        driver_type: DriverType::Null,
    });

    // 创建新的全局结束状态 (Match)
    state_table.push(State {
        state_id: new_end,
        state_type: StateType::Match,
        category: LexemeCategory::None,
    });

    Graph {
        graph_id: new_graph_id,
        num_of_states: total_states,
        edge_table,
        state_table,
    }
}

/// 5. 正闭包运算 (Positive Closure / Plus / +): 一次或多次匹配
/// 就是比闭包运算少了一个新起点到新终点的边
pub fn plus_closure(pNFA: &Graph, new_graph_id: i32) -> Graph {
    let old_states = pNFA.num_of_states;
    let new_start = 0;
    let new_end = old_states + 1;
    let total_states = old_states + 2;

    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 创建新的全局起始状态 (Unmatch)
    state_table.push(State {
        state_id: new_start,
        state_type: StateType::Unmatch,
        category: LexemeCategory::None,
    });

    // 拷贝原 NFA 的状态（ID 全部 +1 偏移）
    for s in &pNFA.state_table {
        let is_match = s.state_type == StateType::Match;
        let new_id = s.state_id + 1;

        state_table.push(State {
            state_id: new_id,
            state_type: if is_match {
                StateType::Unmatch
            } else {
                s.state_type
            },
            category: s.category,
        });

        if is_match {
            // 原终态可以跳回原起点（重复匹配），也可以跳向新终点
            edge_table.push(Edge {
                from_state: new_id,
                next_state: 1,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
            edge_table.push(Edge {
                from_state: new_id,
                next_state: new_end,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }

    // 拷贝原 NFA 的边（ID 全部 +1 偏移）
    for e in &pNFA.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + 1,
            next_state: e.next_state + 1,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    // 新起点到原起点（正闭包必须至少匹配一次，因此不设直接通往新终点的空边）
    edge_table.push(Edge {
        from_state: new_start,
        next_state: 1,
        driver_id: 0,
        driver_type: DriverType::Null,
    });

    // 创建新的全局结束状态 (Match)
    state_table.push(State {
        state_id: new_end,
        state_type: StateType::Match,
        category: LexemeCategory::None,
    });

    Graph {
        graph_id: new_graph_id,
        num_of_states: total_states,
        edge_table,
        state_table,
    }
}

/// 6. 0或者1个运算 (Zero or One / Optional / ?): 零次或一次匹配
#[allow(dead_code)]
pub fn zero_or_one(pNFA: &Graph, new_graph_id: i32) -> Graph {
    let old_states = pNFA.num_of_states;
    let new_start = 0;
    let new_end = old_states + 1;
    let total_states = old_states + 2;

    let mut edge_table = Vec::new();
    let mut state_table = Vec::new();

    // 创建新的全局起始状态 (Unmatch)
    state_table.push(State {
        state_id: new_start,
        state_type: StateType::Unmatch,
        category: LexemeCategory::None,
    });

    // 拷贝原 NFA 的状态（ID 全部 +1 偏移）
    for s in &pNFA.state_table {
        let is_match = s.state_type == StateType::Match;
        let new_id = s.state_id + 1;

        state_table.push(State {
            state_id: new_id,
            state_type: if is_match {
                StateType::Unmatch
            } else {
                s.state_type
            },
            category: s.category,
        });

        if is_match {
            // 原终态只能直接跳向新终点（不能循环跳回起点）
            edge_table.push(Edge {
                from_state: new_id,
                next_state: new_end,
                driver_id: 0,
                driver_type: DriverType::Null,
            });
        }
    }

    // 拷贝原 NFA 的边（ID 全部 +1 偏移）
    for e in &pNFA.edge_table {
        edge_table.push(Edge {
            from_state: e.from_state + 1,
            next_state: e.next_state + 1,
            driver_id: e.driver_id,
            driver_type: e.driver_type,
        });
    }

    // 新起点到原起点、新起点到新终点（允许 0 次直接跳过）
    edge_table.push(Edge {
        from_state: new_start,
        next_state: 1,
        driver_id: 0,
        driver_type: DriverType::Null,
    });
    edge_table.push(Edge {
        from_state: new_start,
        next_state: new_end,
        driver_id: 0,
        driver_type: DriverType::Null,
    });

    // 创建新的全局结束状态 (Match)
    state_table.push(State {
        state_id: new_end,
        state_type: StateType::Match,
        category: LexemeCategory::None,
    });

    Graph {
        graph_id: new_graph_id,
        num_of_states: total_states,
        edge_table,
        state_table,
    }
}
