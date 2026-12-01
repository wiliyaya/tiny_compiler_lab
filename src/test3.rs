#![allow(non_snake_case)]

use std::collections::{HashMap, HashSet, VecDeque};

use crate::test2::{DriverType, Edge, Graph, LexemeCategory, State, StateType};

/// 1. e_closure (ε-闭包函数):
/// 求从一组 NFA 状态出发，仅通过空边 (Null) 能够到达的所有 NFA 状态的集合。
pub fn e_closure(states: &HashSet<i32>, nfa: &Graph) -> HashSet<i32> {
    let mut closure = states.clone();
    let mut stack: Vec<i32> = states.iter().cloned().collect();

    // ε 边可能形成链或环，所以需要反复扩展，使用while
    while let Some(t) = stack.pop() {
        for edge in &nfa.edge_table {
            // 如果存在一条从 t 出发的 Null (ε) 边
            if edge.from_state == t && edge.driver_type == DriverType::Null {
                let u = edge.next_state;
                //如果目标状态还没访问，就加入 closure
                if !closure.contains(&u) {
                    closure.insert(u); //`closure` 集合同时起到去重和防止无限循环的作用。
                    stack.push(u); // 将新发现的状态压入栈中继续搜索
                }
            }
        }
    }
    closure
}

/// 2. move 函数:
/// 求从一组 NFA 状态出发，通过消耗特定的输入驱动（driver_type 和 driver_id），
/// 能够直接到达的下一个 NFA 状态的集合。
pub fn move_states(
    states: &HashSet<i32>,
    driver_id: i32,
    driver_type: DriverType,
    nfa: &Graph,
) -> HashSet<i32> {
    let mut result = HashSet::new();
    for &t in states {
        for edge in &nfa.edge_table {
            if edge.from_state == t
                && edge.driver_type == driver_type
                && edge.driver_id == driver_id
            {
                result.insert(edge.next_state);
            }
        }
    }
    result
}

/// 3. DTran 函数:
/// 复合操作：先对一组 NFA 状态执行 move，再对其结果求 ε-闭包。
/// 这代表了 DFA 在某个输入符号下的状态转移结果。
pub fn d_tran(
    states: &HashSet<i32>,
    driver_id: i32,
    driver_type: DriverType,
    nfa: &Graph,
) -> HashSet<i32> {
    let moved = move_states(states, driver_id, driver_type, nfa);
    e_closure(&moved, nfa)
}

/// 将 NFA 转化为 DFA 的主函数
pub fn nfa_to_dfa(pNFA: &Graph, new_dfa_id: i32) -> Graph {
    // 1. 收集 NFA 中所有用到的非空输入驱动 (driver_type, driver_id)
    let mut alphabet: HashSet<(DriverType, i32)> = HashSet::new();
    for edge in &pNFA.edge_table {
        if edge.driver_type != DriverType::Null {
            alphabet.insert((edge.driver_type, edge.driver_id));
        }
    }

    let mut dfa_edge_table = Vec::new();
    let mut dfa_state_table = Vec::new();

    // 记录所有已发现的 DFA 状态集合及其对应的 DFA 状态 ID
    // Key: 排序后的 NFA 状态集合, Value: 分配给该 DFA 状态的 ID
    let mut dstates_map: HashMap<Vec<i32>, i32> = HashMap::new();
    let mut dstates_queue: VecDeque<Vec<i32>> = VecDeque::new();

    fn state_set_key(states: &HashSet<i32>) -> Vec<i32> {
        let mut key: Vec<i32> = states.iter().copied().collect();
        key.sort_unstable();
        key
    }

    // 2. 初始化：求初态 {0} 的 ε-闭包作为 DFA 的开始状态
    let mut initial_nfa_states = HashSet::new();
    initial_nfa_states.insert(0); // 假设 NFA 起始状态为 0
    let start_closure = e_closure(&initial_nfa_states, pNFA);

    dstates_map.insert(state_set_key(&start_closure), 0);
    dstates_queue.push_back(state_set_key(&start_closure));

    let mut state_counter = 0;

    // 3. 子集构造法主循环
    while let Some(current_key) = dstates_queue.pop_front() {
        let current_set: HashSet<i32> = current_key.iter().copied().collect();
        let current_dfa_id = *dstates_map.get(&current_key).unwrap();

        // 检查当前 DFA 状态是否包含 NFA 的 MATCH（结束）状态
        let mut is_match = false;
        let mut matched_category = LexemeCategory::None;
        for &nfa_s_id in &current_set {
            if let Some(s_ref) = pNFA.state_table.iter().find(|s| s.state_id == nfa_s_id) {
                if s_ref.state_type == StateType::Match {
                    is_match = true;
                    if s_ref.category.priority() > matched_category.priority() {
                        matched_category = s_ref.category; // 继承优先级最高的词类别
                    }
                }
            }
        }

        // 注册到 DFA 状态表
        // 判断集合中是否包含 NFA 的 Match 状态
        // 如果有，当前 DFA 状态就是 Match
        dfa_state_table.push(State {
            state_id: current_dfa_id,
            state_type: if is_match {
                StateType::Match
            } else {
                StateType::Unmatch
            },
            category: matched_category,
        });

        // 对字母表中的每个输入驱动进行变迁测试
        // 对字母表中的每个输入符号执行 d_tran
        for &(driver_type, driver_id) in &alphabet {
            let u = d_tran(&current_set, driver_id, driver_type, pNFA);

            if !u.is_empty() {
                //如果结果非空
                let u_key = state_set_key(&u);
                // 已存在相同集合就复用 DFA 状态
                let next_dfa_id = if let Some(&existing_id) = dstates_map.get(&u_key) {
                    existing_id
                } else {
                    //不存在就分配新 DFA 状态并加入队列
                    state_counter += 1;
                    let new_id = state_counter;
                    dstates_map.insert(u_key, new_id);
                    dstates_queue.push_back(state_set_key(&u));
                    new_id
                };

                // 添加 DFA 的变迁边
                dfa_edge_table.push(Edge {
                    from_state: current_dfa_id,
                    next_state: next_dfa_id,
                    driver_id,
                    driver_type,
                });
            }
        }
    }

    let total_states = dfa_state_table.len() as i32;

    // 返回构建完成的 DFA 图对象
    Graph {
        graph_id: new_dfa_id,
        num_of_states: total_states,
        edge_table: dfa_edge_table,
        state_table: dfa_state_table,
    }
}
