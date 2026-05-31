**1. Technical Details & Summary (2.0 Marks)**

-   **Implementation Strategy:** Does the student explain how they
    loaded the file into memory once and segmented it for threads?

-   **Strategy Distinction:** Do they clearly differentiate between the
    \"separate maps and merge\" approach and the \"direct concurrent map
    update\" approach?

-   **Crate Selection:** For the concurrent-hashmap log, do they
    identify an actively maintained crate (like dashmap) and explain its
    role in reducing the construction bottleneck?

**2. Correctness Testing (2.0 Marks)**

-   **Sequential Oracle:** Did they verify results against the
    sequential implementation?

-   **Bug Preservation:** Did they explicitly mention keeping the
    \"double count for consecutive lines\" bug as required?

-   **Order Independence:** Did they acknowledge that internal list
    order does not matter and explain their use of sorting or set-based
    structures to verify content?

**3. Performance Testing (2.0 Marks)**

-   **Speedup Analysis:** Did they report whether the concurrent-hashmap
    version was faster than the original?

-   **Environment:** Did they specify testing in \--release mode to
    ensure accurate performance metrics?

-   **Edge Cases:** Did they verify performance across different thread
    counts, specifically testing \--num-threads 1 and the default of 8?

**4. Clarity of Exposition (1.5 Marks)**

-   **File Locations:** Are the logs located in
    commit-log/separate-maps.md and commit-log/concurrent-hashmap.md?

-   **Structure:** Does the log follow the suggested structure (Title,
    Summary, Tech Details, Correctness, Performance)?

-   **Conciseness:** Is the explanation professional and free of
    unnecessary fluff?
