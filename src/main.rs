mod char_set;
mod exam_demo;
mod grammar_analysis;
mod lr_analysis;
mod regex_tool;
mod test2;
mod test3;
mod tiny_lexer;

#[cfg(test)]
mod test_suite;

fn main() {
    let arguments: Vec<String> = std::env::args().collect();

    // cargo run -- grammar [tiny]
    // 演示实验二第一题：产生式/非终结符的FIRST和非终结符的FOLLOW。
    if arguments.get(1).map(String::as_str) == Some("grammar") {
        if arguments.get(2).map(String::as_str) == Some("tiny") {
            grammar_analysis::run_tiny_demo();
        } else {
            grammar_analysis::run_demo();
        }
        return;
    }

    // cargo run -- lr [tiny]
    // 演示实验二第二题：LR(0) 项集、DFA、SLR(1) 判定和分析表。
    if arguments.get(1).map(String::as_str) == Some("lr") {
        if arguments.get(2).map(String::as_str) == Some("tiny") {
            lr_analysis::run_tiny_demo();
        } else {
            lr_analysis::run_demo();
        }
        return;
    }

    // cargo run -- regex-tool [规格文件] [源程序]
    // 实验三：从命名正则表达式生成目标语言的词法 DFA，并扫描源程序。
    if arguments.get(1).map(String::as_str) == Some("regex-tool") {
        if let Err(error) = regex_tool::run_cli(
            arguments.get(2).map(String::as_str),
            arguments.get(3).map(String::as_str),
        ) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    // cargo run -- tiny
    // 使用内置的sample.tny演示TINY词法分析。
    //
    // cargo run -- tiny 文件路径
    // 扫描指定的TINY源程序。
    if arguments.get(1).map(String::as_str) == Some("tiny") {
        if let Err(error) = tiny_lexer::run_demo(arguments.get(2).map(String::as_str)) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    // cargo run -- abb
    // 输出正则表达式(a|b)*abb的NFA和DFA，用于实验一验收。
    if arguments.get(1).map(String::as_str) == Some("abb") {
        tiny_lexer::run_abb_demo();
        return;
    }

    // cargo run -- exam
    // 一次性输出现场验收题 1-5 的结果。
    if arguments.get(1).map(String::as_str) == Some("exam") {
        if let Err(error) = exam_demo::run_all() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    println!("请输入您的姓名：");
    let mut name = String::new();
    std::io::stdin().read_line(&mut name).expect("读取输入失败");

    let name = name.trim();
    let _version = "1.1.0";
    println!("Hello,{}", name);
    println!("Hello, world!");
}
