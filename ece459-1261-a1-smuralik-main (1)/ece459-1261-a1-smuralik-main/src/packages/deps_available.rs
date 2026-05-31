use rpkg::debversion;
use crate::Packages;
use crate::packages::Dependency;

impl Packages {
    /// Gets the dependencies of package_name, and prints out whether they are satisfied (and by which library/version) or not.
    pub fn deps_available(&self, package_name: &str) {
        if !self.package_exists(package_name) {
            println!("no such package {}", package_name);
            return;
        }
        println!("Package {}:", package_name);
        // println!("- dependency {:?}", "dep");
        // println!("+ {} satisfied by installed version {}", "dep", "459");
        // some sort of for loop...
        let pkg_num: i32 = *self.get_package_num(package_name);
        let deps : &Vec<Dependency> = self.dependencies.get(&pkg_num).unwrap();
        for dep in deps {
            println!("- dependency {}", format!("\"{}", self.dep2str(dep))); // I think this is the line shifting my output, run a few tests with it (extra/missing quotation marks)
            
            if let Some(satisfying_pkg_num) = self.dep_is_satisfied(dep) {
            let pkg_name = self.get_package_name(satisfying_pkg_num);
            let install_ver = self.installed_debvers.get(&satisfying_pkg_num).unwrap();
            println!("\"+ {} satisfied by installed version {}", pkg_name, install_ver.to_string()); //added a quotation in front of +, lets see if that fixes anything
            } else {
                println!("\"-> not satisfied");   //added a quotation in front of ->, lets see if that fixes anything
            }
        }

        
    }

    /// Returns Some(package) which satisfies dependency dd, or None if not satisfied.
    pub fn dep_is_satisfied(&self, dd:&Dependency) -> Option<i32> {
        // presumably you should loop on dd
        for alt in dd{
            let installed_ver = match self.installed_debvers.get(&alt.package_num) {
                None => continue,
                Some(v) => v,
            };

            match &alt.rel_version {
                None => return Some(alt.package_num),

                Some((op, req_ver_str)) => {
                    let req_ver = req_ver_str.parse::<debversion::DebianVersionNum>().unwrap();

                    if debversion::cmp_debversion_with_op(op, installed_ver, &req_ver) {
                        return Some(alt.package_num);
                    }
                }
            }
        }
        return None;
    }

    /// Returns a Vec of packages which would satisfy dependency dd but for the version.
    /// Used by the how-to-install command, which calls compute_how_to_install().
    pub fn dep_satisfied_by_wrong_version(&self, dd:&Dependency) -> Vec<i32> {
        assert! (self.dep_is_satisfied(dd).is_none());
        // another loop on dd

        let mut result: Vec<i32> = vec![];

        for alt in dd{
            let installed_ver = match self.installed_debvers.get(&alt.package_num) {
                None => continue,
                Some(v) => v,
            };

            let (op, req_ver_str) = match &alt.rel_version {
                None => continue,
                Some(pair) => pair,
            };

            let req_ver = req_ver_str.parse::<debversion::DebianVersionNum>().unwrap();

            if !debversion::cmp_debversion_with_op(op, installed_ver, &req_ver) {
                result.push(alt.package_num);
            }
        }
        return result;
    }
}

