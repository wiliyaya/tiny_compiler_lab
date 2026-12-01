#[derive(Debug, Clone, Copy)]
pub struct CharSet {
    pub index_id: i32, // 字符集id
    #[allow(dead_code)]
    pub segment_id: i32, // 字符集中的段id[cite: 1]
    pub from_char: char, // 段的起始字符[cite: 1]
    pub to_char: char, // 段的结尾字符[cite: 1]
}

pub struct CharSetManager {
    pub p_char_set_table: Vec<CharSet>, // 对应全局的字符集表[cite: 1]
    next_id: i32,                       // 用于生成唯一字符集 ID
}

impl CharSetManager {
    pub fn new() -> Self {
        Self {
            p_char_set_table: Vec::new(),
            next_id: 1,
        }
    }

    /// 直接把一组不重叠的字符区间加入字符集表。
    ///
    /// 实验三的正则工具会先在内部完成字符集并、差和范围运算，
    /// 再把最终区间交给这里，避免重复创建中间字符集。
    pub fn add_ranges(&mut self, ranges: &[(char, char)]) -> i32 {
        assert!(!ranges.is_empty(), "a character set cannot be empty");

        let new_id = self.next_id;
        self.next_id += 1;
        for (segment_id, (from_char, to_char)) in ranges.iter().copied().enumerate() {
            assert!(
                from_char <= to_char,
                "character range start must not exceed its end"
            );
            self.p_char_set_table.push(CharSet {
                index_id: new_id,
                segment_id: segment_id as i32 + 1,
                from_char,
                to_char,
            });
        }

        new_id
    }

    /// 1. 字符的范围运算 (例如 'a'~'z')
    pub fn range(&mut self, from_char: char, to_char: char) -> i32 {
        let new_id = self.next_id;
        self.next_id += 1;

        self.p_char_set_table.push(CharSet {
            index_id: new_id,
            segment_id: 1,
            from_char,
            to_char,
        });

        new_id
    }

    /// 2. 字符的并运算 (例如 'a' | 'b')
    pub fn union_chars(&mut self, c1: char, c2: char) -> i32 {
        let new_id = self.next_id;
        self.next_id += 1;

        self.p_char_set_table.push(CharSet {
            index_id: new_id,
            segment_id: 1,
            from_char: c1,
            to_char: c1,
        });
        self.p_char_set_table.push(CharSet {
            index_id: new_id,
            segment_id: 2,
            from_char: c2,
            to_char: c2,
        });

        new_id
    }

    /// 3. 字符集与字符之间的并运算 (例如 letter | '_')
    pub fn union_set_char(&mut self, char_set_id: i32, c: char) -> i32 {
        let new_id = self.next_id;
        self.next_id += 1;
        let mut seg_id = 1;

        // 收集原有字符集的所有段[cite: 1]
        let existing_segments: Vec<(char, char)> = self
            .p_char_set_table
            .iter()
            .filter(|cs| cs.index_id == char_set_id)
            .map(|cs| (cs.from_char, cs.to_char))
            .collect();

        // 复制原有的段到新字符集中
        for (from, to) in existing_segments {
            self.p_char_set_table.push(CharSet {
                index_id: new_id,
                segment_id: seg_id,
                from_char: from,
                to_char: to,
            });
            seg_id += 1;
        }

        // 添加新字符段
        self.p_char_set_table.push(CharSet {
            index_id: new_id,
            segment_id: seg_id,
            from_char: c,
            to_char: c,
        });

        new_id
    }

    /// 4. 字符集与字符集的并运算 (例如 letter | digit)
    pub fn union_set_set(&mut self, char_set_id1: i32, char_set_id2: i32) -> i32 {
        let new_id = self.next_id;
        self.next_id += 1;
        let mut seg_id = 1;

        // 收集两个字符集的所有段[cite: 1]
        let existing_segments: Vec<(char, char)> = self
            .p_char_set_table
            .iter()
            .filter(|cs| cs.index_id == char_set_id1 || cs.index_id == char_set_id2)
            .map(|cs| (cs.from_char, cs.to_char))
            .collect();

        // 写入新字符集表
        for (from, to) in existing_segments {
            self.p_char_set_table.push(CharSet {
                index_id: new_id,
                segment_id: seg_id,
                from_char: from,
                to_char: to,
            });
            seg_id += 1;
        }

        new_id
    }

    /// 5. 字符集与字符之间的差运算 (例如 letter - 'i')
    pub fn difference(&mut self, char_set_id: i32, c: char) -> i32 {
        let new_id = self.next_id;
        self.next_id += 1;
        let mut seg_id = 1;

        let existing_segments: Vec<(char, char)> = self
            .p_char_set_table
            .iter()
            .filter(|cs| cs.index_id == char_set_id)
            .map(|cs| (cs.from_char, cs.to_char))
            .collect();

        for (from, to) in existing_segments {
            if c >= from && c <= to {
                if from == to {
                    // 如果该段只有一个字符且被减掉了，直接跳过
                    continue;
                } else if c == from {
                    // 位于段首，区间右移
                    self.p_char_set_table.push(CharSet {
                        index_id: new_id,
                        segment_id: seg_id,
                        from_char: ((from as u8) + 1) as char,
                        to_char: to,
                    });
                    seg_id += 1;
                } else if c == to {
                    // 位于段尾，区间左缩
                    self.p_char_set_table.push(CharSet {
                        index_id: new_id,
                        segment_id: seg_id,
                        from_char: from,
                        to_char: ((to as u8) - 1) as char,
                    });
                    seg_id += 1;
                } else {
                    // 位于段中间，分裂为两个段
                    self.p_char_set_table.push(CharSet {
                        index_id: new_id,
                        segment_id: seg_id,
                        from_char: from,
                        to_char: ((c as u8) - 1) as char,
                    });
                    seg_id += 1;
                    self.p_char_set_table.push(CharSet {
                        index_id: new_id,
                        segment_id: seg_id,
                        from_char: ((c as u8) + 1) as char,
                        to_char: to,
                    });
                    seg_id += 1;
                }
            } else {
                // 不在当前段范围内，保持原样
                self.p_char_set_table.push(CharSet {
                    index_id: new_id,
                    segment_id: seg_id,
                    from_char: from,
                    to_char: to,
                });
                seg_id += 1;
            }
        }

        new_id
    }
}
