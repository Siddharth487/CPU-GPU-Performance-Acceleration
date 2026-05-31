**GPU implementation of CNN using Cuda Kernels**


*Summary:*

The changes made to the lab 3 source code files are designed to pipeline the CNN through the use of separate kernels for each sub task. The kernels are inegrated into the rust environment via cuda.rs The three sub tasks of the CNN with custom kernels are convolution, ReLU, and the output layer, implemented in the kernel.cu file. Breaking the process into separate kernels allows each stage to operate  parallel on the GPU between threads. The cuda.rs file is used to mange GPU memory, make calls to the kernels, and transfer data. The implementation follows a similar structure to the CPU implementation, but is multithreaded, allowing parallel operations to execute on the GPU. The kernels are launched in a sequenctial order matching the logic of the CNN (convolution -> ReLU -> output). Each stage reads data from the memory of the previous device ad writes into a new device buffer.


*Technical Details:*

The convolution kernel applies a 5x5 filter to a 100x100 pixel image (stide 5). Each thread computes one cell by doing the dot products of the 5x5 block with the corresponding input region and filter weight, writing the result into a 1D array. The ReLU kernel takes this array as input and rectifies each value, ensuring all -ve elements are set to 0. The output layer kerner then computes the final scores by taking the dot products of the ReLU output and the output weight vectors. Each block corresponds to an output neuron, and each trhead produces a partial sum that is summated at the end to produce the final result.

The rust implementation of CUDA manages the GPU interaction. During initialization, CUDA context made, then the PTX module is loaded, and device memory is allocated for the CNN parameters (the convolution filter matrices and output layer weights). For inference, the inut image is copied from the host memory (input) into device memory, then the program launches three kernels sequentially with CUDA streams. Intermediate buffers are used are used to store the the outputs of the convolution and ReLU kernels. After all kernel operations are complete, a final vector output of 10 elements is copied back from device meory into the host memory to return to the program. The design of of the GPU implementation of the CNN keeps the computationally heavy operations on the GPU, allowing the rust file to act as the controller that mangaes kernel calls and memory transfers.

After the initial run, it was noted that The GPU implmentation was running slower than the the CPU implementation. To improve the runtime of the GPU implementation of the CNN, the output kernel was modified to use 10 blocks with 256 active threads (rather than 1 blcok with 10 active threads). Using 2560 threads concurrently offered a much better utulization of the GPU's available resources, by parallelizing the dot product computation for each neuron more effectivly. Each thread calculates a partial sum of the dot products, using strided loops to allow each thread to sum a separte section, with all results combined using a shared memory reduction block to produce the final output. This drastically increased parallelism, allowing the GPU implementation of the CNN to ececute faster than the CPU implementation.


*Correctness testing:*

To verify correctness, the GPU implementation was executed with the CNN weights and 3 different input datasets (generated using generate.py). The outputs of these sets were compared against the CPU implementation using compare.py (if correct it will not show any differenecs). Since compare.py showed no differences between the two implementations, for 3 different datasets across all 4 ecetesla machines, the GPU implementation repeatably produces the same output as the CPU.


*Performance Evaluation:*

To evaluate perfornamce, the runtime (# microseconds of actual work done) was used as a benchmark for the two implementations. Before imrpoved utilziation of the GPU's reources, the CPU executed the CNN about twice as fast as the GPU (46761 microseconds vs 95207 microseconds respectively). After the parallization improvment, the GPU implementation executed 3 times faster than the CPU, with the GPU taking 15983 microseconds and the CPU taking 46862 microseconds from one test instance. This is also 6x faster than the GPU execution before full utilization was implemented (95207 microseconds down to 15983 microseconds).


*Before parallelizing:*

46761 microseconds of actual work done
ecetesla0:~/ece459-1261-a3-smuralik> cargo run --release -- cuda input/cnn.csv input/in.csv output/out_cuda.csv
    Finished release [optimized] target(s) in 0.09s
     Running `target/release/lab3 cuda input/cnn.csv input/in.csv output/out_cuda.csv`
95207 microseconds of actual work done
ecetesla0:~/ece459-1261-a3-smuralik> python3 compare.py
Comparison finished


*after paralellinzing:*

ecetesla0:~/ece459-1261-a3-smuralik> cargo run --release -- cpu input/cnn.csv input/in.csv output/out.csv
   Compiling lab3 v0.1.0 (/home/smuralik/ece459-1261-a3-smuralik)
    Finished release [optimized] target(s) in 1.64s
     Running `target/release/lab3 cpu input/cnn.csv input/in.csv output/out.csv`
46862 microseconds of actual work done
ecetesla0:~/ece459-1261-a3-smuralik> cargo run --release -- cuda input/cnn.csv input/in.csv output/out_cuda.csv
    Finished release [optimized] target(s) in 0.09s
     Running `target/release/lab3 cuda input/cnn.csv input/in.csv output/out_cuda.csv`
15983 microseconds of actual work done
ecetesla0:~/ece459-1261-a3-smuralik> python3 compare.py


*Generative AI Use Statement*

Generative AI was used to determine different strategies of how to improve execution time of the GPU implementation. The imrproved resouce utilization of the GPU for the output layer kernel was then selected and implemented.