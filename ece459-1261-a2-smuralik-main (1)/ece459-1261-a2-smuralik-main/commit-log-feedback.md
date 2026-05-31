## Concurrent-hashmap
* Technical Details(2) : 1.75
* Correctness(2): 1
* Performance(2): 1.5
* Clarity(1.5) : 1

## Separate-maps
* Technical Details(2) : 1.75
* Correctness(2): 1
* Performance(2): 1.5
* Clarity(1.5): 1

## Comment
	Solid architectural explanation and good discussion of batching and CPU usage. However, you did not explicitly state that the required double-count consecutive-lines behavior is preserved, nor did you explain how order independence was handled during verification. Both implementations were written in a single file instead of the required commit-log paths. Performance discussion lacks a clean structured 1-thread vs 8-thread release comparison. 
