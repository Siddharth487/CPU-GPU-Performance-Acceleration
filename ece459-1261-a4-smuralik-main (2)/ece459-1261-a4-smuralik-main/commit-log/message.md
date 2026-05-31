# Title

Optimizing the hackathon simulation using a combination of I/O hoisting, lock reduction, and dual channels (eceubuntu2)



# Summary

The given code had a few separate points causing a bottleneck in performance. First, the repeated file I/O for each package and idea lookup created an initial pinchpoint. A second point of contention was the per item mutex locking for shared checksums. The final blocking point adressed in the provided solution was the use of a single shared event queue, which caused contention between all thread types. These problems were identified using the flamegraph to identify which operations caused the longest slowdowns. A speedup of roughly 20.5 (ranges between 20-22), with about 3.5x variation was achived on the eceubuntu2 server, using hyperfine with 3 warmup runs.



# Technical details

Anything interesting or noteworthy for the reviewer about how the work is done (3-5 paragraphs)

The first implemented optimization was hoisting the file I/O out of the threads. This bottleneck was caused by repeated filesytem access inside the loops. It was called once per package using `fs::read_to_string`, resulting in 4000 file reads for the starter code. The same problem occured with for ideas, with `fs::read_to_string` being called twice per idea, before rebuilding the cross-product of products * customers on every call. These reads are synchronous and serialized across threads that share the same filesystem. The fix implemented was to read all datafiles into `hackathon()` in `main.rs` once, before threads are spawned. This builds the complete idea name list and package list as a `Vec<String>` wrapped in a `Arc<Vec<String>>`, before passing shared references into each thread. This fully removed the need for per item file I/O.

The second change that was implemented was using local checksum accumulation to remove the need for per-item mutex locking. `Arc<Mutex<Checksum>>` was shared between each idea generated, hence it would be locked between threads. With 4000 packages and 80 ideas using several threads, this created mutex contention every time a thread accessed `Arc<Mutex<Checksum>>` as the threads blocked one another on each iteration of their loops. The local checksum implementation provides a `Checksum` variable in each `run()` method, so all updates from the loops would accumulate in each thread's individual checksum rather than a global one, then merge into the shared checksum when the thread exits, using one lock aquisition. This change was made to `IdeaGenerator::run`, `PackageDownloader::run`, and `Student::run`. Since `Checksum::update` uses XOR, there is not procedural difference in merging locally accumulated checksums vs a global checksum.

The next optimiztion made was splitting the single event queue into two separate channels. With a shared `unbounded` channel to carry the three event types, student, idea and package downloader threads compete for the same queue. This created 2 issues. The first one is that when a student processesing a `DownloadComplete` event wakes up, dequeues and dispatch every time any thread sends anything. The second is when a student is busy and revicies a `NewIdea`, it can't handle it, it gets reenqueued, which leads to all other students wakign up and fighting over one event. The split to two channels streamlines this process, by having `idea_send`/`idea_recv` carry only `NewIdea` and `OutOfIdeas` events, while `pkg_send`/`pkg_recv` only carry `DownloadComplete` events. Students listen on channels using `crossbeam::select!`, which blocks until either channel has a message. This prevents contention between idea events and package events. `IdeaGenerator` still sends `NewIdea` events and inserts `OutOfIdeas` poison pills.

Another optimization made was to replace `std::sync::Mutex` with `parking_lot::Mutex` for The rest of the mutex aquisitions (the single lock per thread at thread exit to merge all checksums). The parking_lot imlpementation is faster under contention, avoids the poisoning overhead, and doesn't require unwrap on the lock guard. This was a smaller change, since some level of synchronization at thread exit is always present. The crossbeam dependancy here was upgraded from `0.7.3` to `0.8` to allow the `select!` macro to be used with local variables (the old version would throw an error).

Finally, another minor modification made was switching pkgs from `Vec` to `VecDeque` in student. The student package buffer was modifed from `Vec<Package>` to `VecDeque<Package>` and `push` replaced by `push_back`. While `drain` is O(n) for both, `VecDeque` avoids element shifting of `Vec' when removed from the front. 



# Testing for correctness

The correctness of the changes was verified by running the binary of the original code (saved as `lab4_original`) and the binary of the optimized code (labelled `lab4`) with the same arguments (`80 2 4000 6 6`) and comparing the 4 global checksums it printed. In every run, the 4 values matched exactly between binaries:

Idea Generator:     bf1ecead4b6b5a4866729ce33057a33e3612a1e388980616d8d78c77122eb9ed
Student Idea:       bf1ecead4b6b5a4866729ce33057a33e3612a1e388980616d8d78c77122eb9ed
Package Downloader: 40bee7e9ca0d6e1c7b9fd92eb882558f4abb64cb285af4af6ab507e8494e6d9c
Student Package:    40bee7e9ca0d6e1c7b9fd92eb882558f4abb64cb285af4af6ab507e8494e6d9c

This was then validated using the Marmoset test cases, where all public test cases passed, confriming that the checksums for Idea Generator, Student Idea, Package Downloader and Student Package match the expected output.



# Testing for performance.

For the initial code, The flamegraph showed wide flat bars, several of which were held by `crossbeam::channel` send and receive operations, as well as `std::sync::Mutex` lock aquisitions. Several of the CPU samples were spent in the kernel scheduling calls instead of user space processes. This pointed to where threads were spending most of their time, showing long wait times rather than long operation times. The `fs::read_to_string` call stack was also visible in IdeasGenerator and PackageDownloader frames which confirmed the aforementioned I/O bottleneck.


The flamegraph of the optimized code, while still having several wide bars, they occured under different processes. The large bars that indicated contention from channel and mutex locks are no longer visible, instead replaced with a stack of several thin bars vertically rising as several "flames" across the chart. The dominant frames now are `sha2::compress`, `hex::encode`, and `hex::decode`, which is intentional work. This shows that the threads now spend most of their CPU time on computation instead of waiting for shared resources. The lack of synchornization dominant bars indicate the bottlenecks have been resolved. 


Hyperfine benchmark results
Performance was measured on `eceubuntu2` using:

```
hyperfine --warmup 3 './target/release/lab4_original' './target/release/lab4'
```

Results:
Original: mean 459.0 ms ± 26.5 ms, range 411.3 ms – 493.9 ms (10 runs)
Optimized: mean 22.5 ms ± 3.1 ms, range 16.1 ms – 36.0 ms (128 runs)
Speedup: 20.42× ± 3.01×

The remaining variance in the binary of the modified code (16.1-36.0ms range) is likely the result of OS thread scheduling nondeterminism between 14 threads, as well as the `crossbeam::select!` macro's psuedo-random operation when both the idea and package channels simultaneously have messages on the line. This can cause differnt orderings for `OutOfIdeas` bouncing between students and across runs. The mean runtime, however, is consistently between 20x and 22x speedup compared to the original, well above the 13.5x speedup required to meet ideal performance specs.

# AI Use Statement

Generative AI was used as a debugging tool for this lab, to help interpret compiler errors. This was particularly needed with implementing crossbeam::select! with parking_lot::Mutex. 

