use std::fs::File;
use std::io::{self, BufRead};
use std::path::Path;
use dashmap::DashMap;
use regex::Regex;
use std::collections::HashMap;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread;
//use dashmap::DashMap;

use crate::LogFormat;
use crate::LogFormat::Linux;
use crate::LogFormat::OpenStack;
use crate::LogFormat::Spark;
use crate::LogFormat::HDFS;
use crate::LogFormat::HPC;
use crate::LogFormat::Proxifier;
use crate::LogFormat::Android;
use crate::LogFormat::HealthApp;

pub fn format_string(lf: &LogFormat) -> String {
    match lf {
        Linux =>
            r"<Month> <Date> <Time> <Level> <Component>(\\[<PID>\\])?: <Content>".to_string(),
        OpenStack =>
            r"'<Logrecord> <Date> <Time> <Pid> <Level> <Component> \[<ADDR>\] <Content>'".to_string(),
        Spark =>
            r"<Date> <Time> <Level> <Component>: <Content>".to_string(),
        HDFS =>
            r"<Date> <Time> <Pid> <Level> <Component>: <Content>".to_string(),
        HPC =>
            r"<LogId> <Node> <Component> <State> <Time> <Flag> <Content>".to_string(),
        Proxifier =>
            r"[<Time>] <Program> - <Content>".to_string(),
        Android =>
            r"<Date> <Time>  <Pid>  <Tid> <Level> <Component>: <Content>".to_string(),
        HealthApp =>
            "<Time>\\|<Component>\\|<Pid>\\|<Content>".to_string()
    }
}

pub fn censored_regexps(lf: &LogFormat) -> Vec<Regex> {
    match lf {
        Linux =>
            vec![Regex::new(r"(\d+\.){3}\d+").unwrap(),
                 Regex::new(r"\w{3} \w{3} \d{2} \d{2}:\d{2}:\d{2} \d{4}").unwrap(),
                 Regex::new(r"\d{2}:\d{2}:\d{2}").unwrap()],
        OpenStack =>
            vec![Regex::new(r"((\d+\.){3}\d+,?)+").unwrap(),
                 Regex::new(r"/.+?\s").unwrap()],
        // I commented out Regex::new(r"\d+").unwrap() because that censors all numbers, which may not be what we want?
        Spark =>
            vec![Regex::new(r"(\d+\.){3}\d+").unwrap(),
                 Regex::new(r"\b[KGTM]?B\b").unwrap(), 
                 Regex::new(r"([\w-]+\.){2,}[\w-]+").unwrap()],
        HDFS =>
            vec![Regex::new(r"blk_(|-)[0-9]+").unwrap(), // block id
                Regex::new(r"(/|)([0-9]+\.){3}[0-9]+(:[0-9]+|)(:|)").unwrap() // IP
                ],
        // oops, numbers require lookbehind, which rust doesn't support, sigh
        //                Regex::new(r"(?<=[^A-Za-z0-9])(\-?\+?\d+)(?=[^A-Za-z0-9])|[0-9]+$").unwrap()]; // Numbers
        HPC =>
            vec![Regex::new(r"=\d+").unwrap()],
        Proxifier =>
            vec![Regex::new(r"<\d+\ssec").unwrap(),
                 Regex::new(r"([\w-]+\.)+[\w-]+(:\d+)?").unwrap(),
                 Regex::new(r"\d{2}:\d{2}(:\d{2})*").unwrap(),
                 Regex::new(r"[KGTM]B").unwrap()],
        Android =>
            vec![Regex::new(r"(/[\w-]+)+").unwrap(),
                 Regex::new(r"([\w-]+\.){2,}[\w-]+").unwrap(),
                 Regex::new(r"\b(\-?\+?\d+)\b|\b0[Xx][a-fA-F\d]+\b|\b[a-fA-F\d]{4,}\b").unwrap()],
        HealthApp => vec![],
    }
}

// https://doc.rust-lang.org/rust-by-example/std_misc/file/read_lines.html
// The output is wrapped in a Result to allow matching on errors
// Returns an Iterator to the Reader of the lines of the file.
fn read_lines<P>(filename: P) -> io::Result<io::Lines<io::BufReader<File>>>
where P: AsRef<Path>, {
    let file = File::open(filename)?;
    Ok(io::BufReader::new(file).lines())
}

fn regex_generator_helper(format: String) -> String {
    let splitters_re = Regex::new(r"(<[^<>]+>)").unwrap();
    let spaces_re = Regex::new(r" +").unwrap();
    //let brackets : &[_] = &['<', '>'];
    let brackets: &[char] = &['<', '>'][..];

    let mut r = String::new();
    let mut prev_end = None;
    for m in splitters_re.find_iter(&format) {
        if let Some(pe) = prev_end {
            let splitter = spaces_re.replace(&format[pe..m.start()], r"\s+");
            r.push_str(&splitter);
        }
        let header = m.as_str().trim_matches(brackets).to_string();
        //let header = m.as_str().trim_matches(&['<', '>'][..]).to_string();
        r.push_str(format!("(?P<{}>.*?)", header).as_str());
        prev_end = Some(m.end());
    }
    return r;
}

pub fn regex_generator(format: String) -> Regex {
    return Regex::new(format!("^{}$", regex_generator_helper(format)).as_str()).unwrap();
}

#[test]
fn test_regex_generator_helper() {
    let linux_format = r"<Month> <Date> <Time> <Level> <Component>(\[<PID>\])?: <Content>".to_string();
    assert_eq!(regex_generator_helper(linux_format), r"(?P<Month>.*?)\s+(?P<Date>.*?)\s+(?P<Time>.*?)\s+(?P<Level>.*?)\s+(?P<Component>.*?)(\[(?P<PID>.*?)\])?:\s+(?P<Content>.*?)");

    let openstack_format = r"<Logrecord> <Date> <Time> <Pid> <Level> <Component> (\[<ADDR>\])? <Content>".to_string();
    assert_eq!(regex_generator_helper(openstack_format), r"(?P<Logrecord>.*?)\s+(?P<Date>.*?)\s+(?P<Time>.*?)\s+(?P<Pid>.*?)\s+(?P<Level>.*?)\s+(?P<Component>.*?)\s+(\[(?P<ADDR>.*?)\])?\s+(?P<Content>.*?)");
}

/// Replaces provided (domain-specific) regexps with <*> in the log_line.
fn apply_domain_specific_re(log_line: String, domain_specific_re:&Vec<Regex>) -> String {
    let mut line = format!(" {}", log_line);
    for s in domain_specific_re {
        line = s.replace_all(&line, "<*>").to_string();
    }
    return line;
}

#[test]
fn test_apply_domain_specific_re() {
    let line = "q2.34.4.5 Jun 14 15:16:02 combo sshd(pam_unix)[19937]: check pass; Fri Jun 17 20:55:07 2005 user unknown".to_string();
    let censored_line = apply_domain_specific_re(line, &censored_regexps(&Linux));
    assert_eq!(censored_line, " q<*> Jun 14 <*> combo sshd(pam_unix)[19937]: check pass; <*> user unknown");
}

pub fn token_splitter(log_line: String, re:&Regex, domain_specific_re:&Vec<Regex>) -> Vec<String> {
    if let Some(m) = re.captures(log_line.trim()) {
        let message = m.name("Content").unwrap().as_str().to_string();
        // println!("{}", &message);
        let line = apply_domain_specific_re(message, domain_specific_re);
        return line.trim().split_whitespace().map(|s| s.to_string()).collect();
    } else {
        return vec![];
    }
}

#[test]
fn test_token_splitter() {
    let line = "Jun 14 15:16:02 combo sshd(pam_unix)[19937]: check pass; user unknown".to_string();
    let re = regex_generator(format_string(&Linux));
    let split_line = token_splitter(line, &re, &censored_regexps(&Linux));
    assert_eq!(split_line, vec!["check", "pass;", "user", "unknown"]);
}

// processes line, adding to the end of line the first two tokens from lookahead_line, and returns the last 2 tokens on this line
fn process_dictionary_builder_line(line: String, lookahead_line: Option<String>, regexp:&Regex, regexps:&Vec<Regex>, dbl: &mut HashMap<String, i32>, trpl: &mut HashMap<String, i32>, all_token_list: &mut Vec<String>, prev1: Option<String>, prev2: Option<String>) -> (Option<String>, Option<String>) {
    let (next1, next2) = match lookahead_line {
        None => (None, None),
        Some(ll) => {
            let next_tokens = token_splitter(ll, &regexp, &regexps);
            match next_tokens.len() {
                0 => (None, None),
                1 => (Some(next_tokens[0].clone()), None),
                _ => (Some(next_tokens[0].clone()), Some(next_tokens[1].clone()))
            }
        }
    };

    let mut tokens = token_splitter(line, &regexp, &regexps);
    if tokens.is_empty() {
        return (None, None);
    }
    tokens.iter().for_each(|t| if !all_token_list.contains(t) { all_token_list.push(t.clone()) } );

    // keep this for later when we'll return it
    let last1 = match tokens.len() {
        0 => None,
        n => Some(tokens[n-1].clone())
    };
    let last2 = match tokens.len() {
        0 => None,
        1 => None,
        n => Some(tokens[n-2].clone())
    };

    let mut tokens2_ = match prev1 {
        None => tokens,
        Some(x) => { let mut t = vec![x]; t.append(&mut tokens); t}
    };
    let mut tokens2 = match next1 {
        None => tokens2_,
        Some(x) => { tokens2_.push(x); tokens2_ }
    };

    for doubles in tokens2.windows(2) {
        let double_tmp = format!("{}^{}", doubles[0], doubles[1]);
	*dbl.entry(double_tmp.to_owned()).or_default() += 1;
    }

    let mut tokens3_ = match prev2 {
        None => tokens2,
        Some(x) => { let mut t = vec![x]; t.append(&mut tokens2); t}
    };
    let tokens3 = match next2 {
        None => tokens3_,
        Some(x) => { tokens3_.push(x); tokens3_ }
    };
    for triples in tokens3.windows(3) {
        let triple_tmp = format!("{}^{}^{}", triples[0], triples[1], triples[2]);
	*trpl.entry(triple_tmp.to_owned()).or_default() += 1;
    }
    return (last1, last2);
}

fn dictionary_builder_concurrent(
    lines: Arc<Vec<String>>,
    re: Regex,
    regexps: Vec<Regex>,
    mut num_threads: usize,
) -> (HashMap<String, i32>, HashMap<String, i32>, Vec<String>) {
    assert!(num_threads >= 1, "--num-threads must be >= 1");
    if lines.is_empty() {
        return (HashMap::new(), HashMap::new(), Vec::new());
    }
    num_threads = num_threads.min(lines.len());
  
    //let lines_arc: Arc<Vec<String>> = Arc::new(lines);
    let re_arc: Arc<Regex> = Arc::new(re);
    let regexps_arc: Arc<Vec<Regex>> = Arc::new(regexps);

    let dbl_dash: Arc<DashMap<String, i32>> = Arc::new(DashMap::new());
    let trpl_dash: Arc<DashMap<String, i32>> = Arc::new(DashMap::new());

    let base = lines.len() / num_threads;
    let rem = lines.len() % num_threads;

    let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(num_threads);
    let mut start: usize = 0;
    for i in 0..num_threads {
        let extra = if i < rem { 1 } else { 0 };
        let end = start + base + extra;
        ranges.push((start, end));
        start = end;
    }

    let mut handles: Vec<thread::JoinHandle<Vec<String>>> = Vec::with_capacity(num_threads);

    let batch_size: usize = 2000;      // number of lines per thread before cycling
    let map_capacity: usize = 5000;    // initial size for hashmaps

    for (start, end) in ranges {
        let lines_cloned = Arc::clone(&lines);
        let re_cloned = Arc::clone(&re_arc);
        let regexps_cloned = Arc::clone(&regexps_arc);
        let dbl_cloned = Arc::clone(&dbl_dash);
        let trpl_cloned = Arc::clone(&trpl_dash);

        handles.push(thread::spawn(move || -> Vec<String> {
            let mut local_tokens: Vec<String> = Vec::new();
     
            let mut batch_dbl: HashMap<String, i32> = HashMap::with_capacity(map_capacity);
            let mut batch_trpl: HashMap<String, i32> = HashMap::with_capacity(map_capacity);
   
            let (mut prev1, mut prev2) = seed_prev_tokens(&*lines_cloned, start, &*re_cloned, &*regexps_cloned);

            let mut processed_lines: usize = 0;

            for i in start..end {
                let lookahead = if i + 1 < lines_cloned.len() {
                    Some(lines_cloned[i + 1].clone())
                } else {
                    None
                };

                (prev1, prev2) = process_dictionary_builder_line(
                    lines_cloned[i].clone(),
                    lookahead,
                    &*re_cloned,
                    &*regexps_cloned,
                    &mut batch_dbl,
                    &mut batch_trpl,
                    &mut local_tokens,
                    prev1,
                    prev2,
                );

                processed_lines += 1;

    
                if processed_lines >= batch_size {
                    for (k, v) in batch_dbl.iter() {
                        *dbl_cloned.entry(k.clone()).or_default() += *v;
                    }
                    for (k, v) in batch_trpl.iter() {
                        *trpl_cloned.entry(k.clone()).or_default() += *v;
                    }
                    batch_dbl.clear();
                    batch_trpl.clear();
                    processed_lines = 0;
                }
            }


            for (k, v) in batch_dbl {
                *dbl_cloned.entry(k).or_default() += v;
            }
            for (k, v) in batch_trpl {
                *trpl_cloned.entry(k).or_default() += v;
            }

            local_tokens
        }));
    }

    let mut final_tokens: Vec<String> = Vec::new();
    for h in handles {
        let tokens = h.join().expect("thread panicked");
        for t in tokens {
            if !final_tokens.contains(&t) {
                final_tokens.push(t);
            }
        }
    }

    let mut final_dbl: HashMap<String, i32> = HashMap::new();
    for entry in dbl_dash.iter() {
        final_dbl.insert(entry.key().clone(), *entry.value());
    }

    let mut final_trpl: HashMap<String, i32> = HashMap::new();
    for entry in trpl_dash.iter() {
        final_trpl.insert(entry.key().clone(), *entry.value());
    }

    (final_dbl, final_trpl, final_tokens)

}

fn dictionary_builder(raw_fn: String, format: String, regexps: Vec<Regex>) -> (HashMap<String, i32>, HashMap<String, i32>, Vec<String>) {
    let mut dbl = HashMap::new();
    let mut trpl = HashMap::new();
    let mut all_token_list = vec![];
    let regex = regex_generator(format);

    let mut prev1 = None; let mut prev2 = None;

    if let Ok(lines) = read_lines(raw_fn) {
        let mut lp = lines.peekable();
        loop {
            match lp.next() {
                None => break,
                Some(Ok(ip)) =>
                    match lp.peek() {
                        None =>
                            (prev1, prev2) = process_dictionary_builder_line(ip, None, &regex, &regexps, &mut dbl, &mut trpl, &mut all_token_list, prev1, prev2),
                        Some(Ok(next_line)) =>
                            (prev1, prev2) = process_dictionary_builder_line(ip, Some(next_line.clone()), &regex, &regexps, &mut dbl, &mut trpl, &mut all_token_list, prev1, prev2),
                        Some(Err(_)) => {} // meh, some weirdly-encoded line, throw it out
                    }
                Some(Err(_)) => {} // meh, some weirdly-encoded line, throw it out
            }
        }
    }
    return (dbl, trpl, all_token_list)
}

fn load_lines(raw_fn: String) -> Vec<String> {
   let mut out = vec![];
   if let Ok(lines) = read_lines(raw_fn) {
       for line in lines {
              if let Ok(ip) = line {
                out.push(ip);
              }
       }
    }
    out
}

fn seed_prev_tokens(lines: &Vec<String>, start: usize, re:&Regex, rx: &Vec<Regex>) -> (Option<String>, Option<String>) {
    if start == 0 {
        return (None, None);
    }

    let toks = token_splitter(lines[start-1].clone(), re, rx);
    if toks.is_empty() {
        return(None, None);
    }
    let prev1 = Some(toks[toks.len()-1].clone());
    let prev2 = if toks.len() > 1{
        Some(toks[toks.len()-2].clone())
    }
    else{
        None
    };

    (prev1, prev2)

}

#[test]
fn test_dictionary_builder_process_line_lookahead_is_none() {
    let line = "Jun 14 15:16:02 combo sshd(pam_unix)[19937]: check pass; user unknown".to_string();
    let re = regex_generator(format_string(&Linux));
    let mut dbl = HashMap::new();
    let mut trpl = HashMap::new();
    let mut all_token_list = vec![];
    let (last1, last2) = process_dictionary_builder_line(line, None, &re, &censored_regexps(&Linux), &mut dbl, &mut trpl, &mut all_token_list, None, None);
    assert_eq!((last1, last2), (Some("unknown".to_string()), Some("user".to_string())));

    let mut dbl_oracle = HashMap::new();
    dbl_oracle.insert("user^unknown".to_string(), 1);
    dbl_oracle.insert("pass;^user".to_string(), 1);
    dbl_oracle.insert("check^pass;".to_string(), 1);
    assert_eq!(dbl, dbl_oracle);

    let mut trpl_oracle = HashMap::new();
    trpl_oracle.insert("pass;^user^unknown".to_string(), 1);
    trpl_oracle.insert("check^pass;^user".to_string(), 1);
    assert_eq!(trpl, trpl_oracle);
}

#[test]
fn test_dictionary_builder_process_line_lookahead_is_some() {
    let line = "Jun 14 15:16:02 combo sshd(pam_unix)[19937]: check pass; user unknown".to_string();
    let next_line = "Jun 14 15:16:02 combo sshd(pam_unix)[19937]: baz bad".to_string();
    let re = regex_generator(format_string(&Linux));
    let mut dbl = HashMap::new();
    let mut trpl = HashMap::new();
    let mut all_token_list = vec![];
    let (last1, last2) = process_dictionary_builder_line(line, Some(next_line), &re, &censored_regexps(&Linux), &mut dbl, &mut trpl, &mut all_token_list, Some("foo".to_string()), Some("bar".to_string()));
    assert_eq!((last1, last2), (Some("unknown".to_string()), Some("user".to_string())));

    let mut dbl_oracle = HashMap::new();
    dbl_oracle.insert("unknown^baz".to_string(), 1);
    dbl_oracle.insert("foo^check".to_string(), 1);
    dbl_oracle.insert("user^unknown".to_string(), 1);
    dbl_oracle.insert("pass;^user".to_string(), 1);
    dbl_oracle.insert("check^pass;".to_string(), 1);
    assert_eq!(dbl, dbl_oracle);

    let mut trpl_oracle = HashMap::new();
    trpl_oracle.insert("pass;^user^unknown".to_string(), 1);
    trpl_oracle.insert("check^pass;^user".to_string(), 1);
    trpl_oracle.insert("unknown^baz^bad".to_string(), 1);
    trpl_oracle.insert("foo^check^pass;".to_string(), 1);
    trpl_oracle.insert("bar^foo^check".to_string(), 1);
    trpl_oracle.insert("user^unknown^baz".to_string(), 1);
    assert_eq!(trpl, trpl_oracle);
}

pub fn parse_raw(raw_fn: String, lf:&LogFormat) -> (HashMap<String, i32>, HashMap<String, i32>, Vec<String>) {
    let (double_dict, triple_dict, all_token_list) = dictionary_builder(raw_fn, format_string(&lf), censored_regexps(&lf));
    println!("double dictionary list len {}, triple {}, all tokens {}", double_dict.len(), triple_dict.len(), all_token_list.len());
    return (double_dict, triple_dict, all_token_list);
}

#[test]
fn test_parse_raw_linux() {
    let (double_dict, triple_dict, all_token_list) = parse_raw("data/from_paper.log".to_string(), &Linux);
    let all_token_list_oracle = vec![
        "hdfs://hostname/2kSOSP.log:21876+7292".to_string(),
        "hdfs://hostname/2kSOSP.log:14584+7292".to_string(),
        "hdfs://hostname/2kSOSP.log:0+7292".to_string(),
        "hdfs://hostname/2kSOSP.log:7292+7292".to_string(),
        "hdfs://hostname/2kSOSP.log:29168+7292".to_string()
    ];
    assert_eq!(all_token_list, all_token_list_oracle);
    let mut double_dict_oracle = HashMap::new();
    double_dict_oracle.insert("hdfs://hostname/2kSOSP.log:14584+7292^hdfs://hostname/2kSOSP.log:0+7292".to_string(), 2);
    double_dict_oracle.insert("hdfs://hostname/2kSOSP.log:21876+7292^hdfs://hostname/2kSOSP.log:14584+7292".to_string(), 2);
    double_dict_oracle.insert("hdfs://hostname/2kSOSP.log:7292+7292^hdfs://hostname/2kSOSP.log:29168+7292".to_string(), 2);
    double_dict_oracle.insert("hdfs://hostname/2kSOSP.log:0+7292^hdfs://hostname/2kSOSP.log:7292+7292".to_string(), 2);
    assert_eq!(double_dict, double_dict_oracle);
    let mut triple_dict_oracle = HashMap::new();
    triple_dict_oracle.insert("hdfs://hostname/2kSOSP.log:0+7292^hdfs://hostname/2kSOSP.log:7292+7292^hdfs://hostname/2kSOSP.log:29168+7292".to_string(), 1);
    triple_dict_oracle.insert("hdfs://hostname/2kSOSP.log:14584+7292^hdfs://hostname/2kSOSP.log:0+7292^hdfs://hostname/2kSOSP.log:7292+7292".to_string(), 1);
    triple_dict_oracle.insert("hdfs://hostname/2kSOSP.log:21876+7292^hdfs://hostname/2kSOSP.log:14584+7292^hdfs://hostname/2kSOSP.log:0+7292".to_string(), 1);
    assert_eq!(triple_dict, triple_dict_oracle);
}

/// standard mapreduce invert map: given {<k1, v1>, <k2, v2>, <k3, v1>}, returns ([v1, v2] (sorted), {<v1, [k1, k3]>, <v2, [k2]>})
pub fn reverse_dict(d: &HashMap<String, i32>) -> (BTreeSet<i32>, HashMap<i32, Vec<String>>) {
    let mut reverse_d: HashMap<i32, Vec<String>> = HashMap::new();
    let mut val_set: BTreeSet<i32> = BTreeSet::new();

    for (key, val) in d.iter() {
        if reverse_d.contains_key(val) {
            let existing_keys = reverse_d.get_mut(val).unwrap();
            existing_keys.push(key.to_string());
        } else {
            reverse_d.insert(*val, vec![key.to_string()]);
            val_set.insert(*val);
        }
    }
    return (val_set, reverse_d);
}

pub fn print_dict(s: &str, d: &HashMap<String, i32>) {
    let (val_set, reverse_d) = reverse_dict(d);

    println!("printing dict: {}", s);
    for val in &val_set {
        println!("{}: {:?}", val, reverse_d.get(val).unwrap());
    }
    println!("---");
}

pub fn parse_raw_with_threads(raw_fn: String, lf:&LogFormat, mut num_threads: usize, single_map: bool) -> (HashMap<String, i32>, HashMap<String, i32>, Vec<String>) {
    assert!(num_threads >= 1, "--num-threads must be >= 1");

    let format = format_string(lf);
    let re = regex_generator(format);
    let lines = Arc::new(load_lines(raw_fn));

    if lines.is_empty() {
        return (HashMap::new(), HashMap::new(), vec![]);
    }

    num_threads = num_threads.min(lines.len());

    if single_map{
        let base = lines.len()/ num_threads;
        let rem = lines.len() % num_threads;
        let mut ranges = vec![];
        let mut start = 0usize;
        for i in 0..num_threads{
            let extra = if i < rem{1} else {0};
            let end = start + base + extra;
            ranges.push((start, end));
            start = end;
        }

        let mut handles = vec![];
        for (start, end) in ranges {
            let lines_cloned = Arc::clone(&lines);
            let re_cloned = re.clone();
            let regexps_cloned = censored_regexps(&lf);
            
            handles.push(thread::spawn( move || -> (HashMap<String, i32>, HashMap<String, i32>, Vec<String>) {
                let mut dbl = HashMap::new();
                let mut trpl = HashMap::new();
                let mut local_tokens: Vec<String> = vec![];

                let (mut prev1, mut prev2) = seed_prev_tokens(&*lines_cloned, start, &re_cloned, &regexps_cloned);
                
                for i in start..end {
                    let lookahead_line = if i + 1 < lines_cloned.len() {
                        Some(lines_cloned[i+1].clone())
                    } else {
                        None
                    };

                    (prev1, prev2) = process_dictionary_builder_line(lines_cloned[i].clone(), lookahead_line, &re_cloned, &regexps_cloned, &mut dbl, &mut trpl, &mut local_tokens, prev1, prev2);
                }
                return (dbl, trpl, local_tokens);
            },
        ));
        }
        
        let mut final_dbl: HashMap<String, i32> = HashMap::new();
        let mut final_trpl: HashMap<String, i32> = HashMap::new();
        let mut final_tokens: Vec<String> = vec![];

        for handle in handles {
            let (d,t, tokens) = handle.join().unwrap();
            for (k, v) in d{
                *final_dbl.entry(k).or_insert(0) += v;
            }
            for (k, v) in t{
                *final_trpl.entry(k).or_insert(0) += v;
            }
            for tok in tokens {
                if !final_tokens.contains(&tok) {
                final_tokens.push(tok);
                }
            }
        }

        println!("double dictionary list len {}, triple {}, all tokens {}", final_dbl.len(), final_trpl.len(), final_tokens.len());
        return (final_dbl, final_trpl, final_tokens);

    }
    else{
        let (double_dict, triple_dict, tokens) = dictionary_builder_concurrent(lines, re, censored_regexps(lf), num_threads);
        println!("double dictionary list len {}, triple {}, all tokens {}", double_dict.len(), triple_dict.len(), tokens.len());
        return (double_dict, triple_dict, tokens);
    }


}




