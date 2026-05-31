use crate::Packages;
use crate::packages::Dependency;

impl Packages {
    /// Computes a solution for the transitive dependencies of package_name; when there is a choice A | B | C, 
    /// chooses the first option A. Returns a Vec<i32> of package numbers.
    ///
    /// Note: does not consider which packages are installed.
    pub fn transitive_dep_solution(&self, package_name: &str) -> Vec<i32> {
        if !self.package_exists(package_name) {
            return vec![];
        }

        let deps : &Vec<Dependency> = &*self.dependencies.get(self.get_package_num(package_name)).unwrap();
        let mut dependency_set = vec![];

        // implement worklist
        for dep in deps {
            if let Some(first_alternative) = dep.first() {
                let pkg = first_alternative.package_num;
                if !dependency_set.contains(&pkg) {
                    dependency_set.push(pkg);
                }
            }
        }

        let mut i = 0; 
        while i < dependency_set.len() {
            let curr_pkg_num = dependency_set[i];

            if let Some(curr_deps) = self.dependencies.get(&curr_pkg_num) {
                for dep in curr_deps {
                    if let Some(first_alternative) = dep.first() {
                        let next_pkg_num = first_alternative.package_num;
                        if !dependency_set.contains(&next_pkg_num) {
                            dependency_set.push(next_pkg_num);
                        }

                    }    
                }
            }
            i += 1;
        }

        return dependency_set;
    }

    /// Computes a set of packages that need to be installed to satisfy package_name's deps given the current installed packages.
    /// When a dependency A | B | C is unsatisfied, there are two possible cases:
    ///   (1) there are no versions of A, B, or C installed; pick the alternative with the highest version number (yes, compare apples and oranges).
    ///   (2) at least one of A, B, or C is installed (say A, B), but with the wrong version; of the installed packages (A, B), pick the one with the highest version number.
    pub fn compute_how_to_install(&self, package_name: &str) -> Vec<i32> {
        if !self.package_exists(package_name) {
            return vec![];
        }
        let mut dependencies_to_add : Vec<i32> = vec![];

        // implement more sophisticated worklist
        let pkg_num: i32 = *self.get_package_num(package_name);
        let deps : &Vec<Dependency> = self.dependencies.get(&pkg_num).unwrap();
        

        for dep in deps{
            if self.dep_is_satisfied(dep).is_some(){
                continue;
            }
        
            let wrong_version_installed = self.dep_satisfied_by_wrong_version(dep);

            let chosen_pkg: i32;
            if !wrong_version_installed.is_empty() {
                chosen_pkg = *wrong_version_installed.iter().max_by(|a, b| { //within wrong versions, choose highest version
                    let ver_a = self.installed_debvers.get(a).unwrap();
                    let ver_b = self.installed_debvers.get(b).unwrap();
                    ver_a.cmp(ver_b)
                }).unwrap();
            } else {
                // No wrong version installed, so choose the highest version among alternatives
                chosen_pkg = dep.iter().map(|alt| alt.package_num).max_by(|a, b| {
                    let ver_a = self.available_debvers.get(a).unwrap();
                    let ver_b = self.available_debvers.get(b).unwrap();
                    ver_a.cmp(ver_b)
                }).unwrap();
            }
            // add selected package to dependencies_to_add if not already present
            if !dependencies_to_add.contains(&chosen_pkg) {
                dependencies_to_add.push(chosen_pkg);
            }
        }

        let mut i = 0;
        while i <dependencies_to_add.len(){
            let curr_pkg_num = dependencies_to_add[i];

            if let Some(curr_deps) = self.dependencies.get(&curr_pkg_num) {
                for dep in curr_deps {
                    if self.dep_is_satisfied(dep).is_some(){
                        continue;
                    }

                    let wrong_version_installed = self.dep_satisfied_by_wrong_version(dep);

                    let chosen_pkg: i32;
                    if !wrong_version_installed.is_empty() {
                        chosen_pkg = *wrong_version_installed.iter().max_by(|a, b| { //within wrong versions, choose highest version
                            let ver_a = self.installed_debvers.get(a).unwrap();
                            let ver_b = self.installed_debvers.get(b).unwrap();
                            ver_a.cmp(ver_b)
                        }).unwrap();
                    } else {
                        // No wrong version installed, so choose the highest version among alternatives
                        chosen_pkg = dep.iter().map(|alt| alt.package_num).max_by(|a, b| {
                            let ver_a = self.available_debvers.get(a).unwrap();
                            let ver_b = self.available_debvers.get(b).unwrap();
                            ver_a.cmp(ver_b)
                        }).unwrap();
                    }
                    // add selected package to dependencies_to_add if not already present
                            if !dependencies_to_add.contains(&chosen_pkg) {
                                dependencies_to_add.push(chosen_pkg);
                            }
                }
            }

            i += 1;

        }



        return dependencies_to_add;
    }
}
