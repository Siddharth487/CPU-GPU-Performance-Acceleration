use std::fs::File;
use std::io::{self, BufRead};
use std::path::Path;

use regex::Regex;

use crate::Packages;
use crate::packages::{Dependency, RelVersionedPackageNum};

use rpkg::debversion;

const KEYVAL_REGEX : &str = r"^(?P<key>(\w|-)+): (?P<value>.+)";
const PKGNAME_AND_VERSION_REGEX : &str = r"(?P<pkg>(\w|\.|\+|-)+)( \((?P<op>(<|=|>)(<|=|>)?) (?P<ver>.*)\))?";

impl Packages {
    /// Loads packages and version numbers from a file, calling get_package_num_inserting on the package name
    /// and inserting the appropriate value into the installed_debvers map with the parsed version number.
    pub fn parse_installed(&mut self, filename: &str) {
        let kv_regexp = Regex::new(KEYVAL_REGEX).unwrap();
        if let Ok(lines) = read_lines(filename) {
            let mut current_package_num = 0;
            for line in lines {
                if let Ok(ip) = line {
                    // do something with ip 
                    if let Some(captures) = kv_regexp.captures(&ip) {
                        let key = captures.name("key").unwrap().as_str();
                        let value = captures.name("value").unwrap().as_str();

                        match key {
                            "Package" => {
                                current_package_num = self.get_package_num_inserting(value);
                            }
                            "Version" => {
                                let debver = value.trim().parse::<debversion::DebianVersionNum>().unwrap();
                                self.installed_debvers.insert(current_package_num, debver);
                            }
                            _ => {} // catch all other keys and do nothing
                        }

                            
                    }
                }
        }
        println!("Packages installed: {}", self.installed_debvers.keys().len());
    }
}

    /// Loads packages, version numbers, dependencies, and md5sums from a file, calling get_package_num_inserting on the package name
    /// and inserting the appropriate values into the dependencies, md5sum, and available_debvers maps.
    pub fn parse_packages(&mut self, filename: &str) {
        let kv_regexp = Regex::new(KEYVAL_REGEX).unwrap();
        let pkgver_regexp = Regex::new(PKGNAME_AND_VERSION_REGEX).unwrap();

        if let Ok(lines) = read_lines(filename) {
            let mut current_package_num = 0;
            for line in lines {
                if let Ok(ip) = line {
                    // do more things with ip
                    if let Some(captures) = kv_regexp.captures(&ip) {
                        let key = captures.name("key").unwrap().as_str();
                        let value = captures.name("value").unwrap().as_str();

                        match key {
                            "Package" => {
                                current_package_num = self.get_package_num_inserting(value);
                            }
                            "Version" => {
                                let debver = value.trim().parse::<debversion::DebianVersionNum>().unwrap();
                                self.available_debvers.insert(current_package_num, debver);
                            }
                            "MD5sum" => {
                                self.md5sums.insert(current_package_num, value.trim().to_owned());
                            }
                            "Depends" => {
                                let mut all_deps : Vec<Dependency> = Vec::new();
                                
                                // or condition for ,
                                for dep_group in value.split(",") {
                                    let dep_group = dep_group.trim();
                                    if dep_group.is_empty() {
                                        continue;
                                    }
                                    // and condition for |
                                    let mut alternatives: Dependency = Vec::new();

                                    for alt in dep_group.split("|") {
                                        let alt = alt.trim();
                                        if alt.is_empty() {
                                            continue;
                                        }
                                        if let Some(dep_captures) = pkgver_regexp.captures(alt) {
                                            let dep_pkg_name = dep_captures.name("pkg").unwrap().as_str().trim();
                                            let dep_pkg_num = self.get_package_num_inserting(dep_pkg_name);

                                            let rel_version = match (dep_captures.name("op"), dep_captures.name("ver")) {
                                                (Some(op_match), Some(ver_match)) => {
                                                    let op = op_match.as_str().parse::<debversion::VersionRelation>().unwrap();
                                                    let ver = ver_match.as_str().to_string();
                                                    Some( (op, ver) )
                                                }
                                            
                                                _ => None
                                            };
                                            alternatives.push(RelVersionedPackageNum {
                                                package_num: dep_pkg_num,
                                                rel_version: rel_version,
                                            });
                                    }       
                            
                                }
                                if !alternatives.is_empty() {
                                    all_deps.push(std::mem::take(&mut alternatives));
                                    //all_deps.push(alternatives);
                                    }
                            } 
                          self.dependencies.insert(current_package_num, all_deps);
                        }
                        _ => {} // catch all other keys and do nothing
                          
                        }
                    }

                }
            }
        }
        println!("Packages available: {}", self.available_debvers.keys().len());
    }
}

 



// standard template code downloaded from the Internet somewhere
fn read_lines<P>(filename: P) -> io::Result<io::Lines<io::BufReader<File>>>
where P: AsRef<Path>, {
    let file = File::open(filename)?;
    Ok(io::BufReader::new(file).lines())
}
