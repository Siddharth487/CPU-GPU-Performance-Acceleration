// Very minimal skeleton for the kernel

#include <stdio.h>

#define INPUT_DIM 100
#define FILTER_DIM 5
#define CONV_OUT_DIM 20      // 100 / 5
#define CONV_LAYER_SIZE 10
#define OUT_NEURON_DIM 4000  // 10 * 20 * 20
#define OUT_LAYER_SIZE 10

//  KERNEL 1: Convolution 
extern "C" __global__ void convolution(
    const double* input,       // 100*100
    const double* conv_layer,  // 10*(5*5)
    double* conv_output        // 10*(20*20)
) {
    int f = blockIdx.x;    
    int i = blockIdx.y;    
    int j = threadIdx.x;   

    double sum = 0.0;
    for (int x = 0; x < FILTER_DIM; x++) {
        for (int y = 0; y < FILTER_DIM; y++) {
            double in_val   = input[(i * FILTER_DIM + x) * INPUT_DIM + (j * FILTER_DIM + y)];
            double filt_val = conv_layer[f * FILTER_DIM * FILTER_DIM + x * FILTER_DIM + y];
            sum += in_val * filt_val;
        }
    }
    conv_output[f * CONV_OUT_DIM * CONV_OUT_DIM + i * CONV_OUT_DIM + j] = sum;
}

// KERNEL 2: ReLU 
extern "C" __global__ void relu(double* conv_output) {
    int idx = blockIdx.x * blockDim.x + threadIdx.x; 
    if (idx < OUT_NEURON_DIM && conv_output[idx] < 0.0)
        conv_output[idx] = 0.0; // if value is negative, set to 0
}

// KERNEL 3: Output layer
extern "C" __global__ void output_layer(
    const double* conv_output,  // 4000 values from ReLU
    const double* weights,      // 10*4000 row-major
    double* output              // 10
) {
      int neuron = blockIdx.x;
    int tid = threadIdx.x;

    if (neuron >= OUT_LAYER_SIZE) return;

    __shared__ double partial[256];

    double sum = 0.0;

    for (int i = tid; i < OUT_NEURON_DIM; i += blockDim.x) {
        sum += conv_output[i] * weights[neuron * OUT_NEURON_DIM + i];
    }

    partial[tid] = sum;
    __syncthreads();

    for (int stride = blockDim.x / 2; stride > 0; stride /= 2) {
        if (tid < stride) {
            partial[tid] += partial[tid + stride];
        }
        __syncthreads();
    }

    if (tid == 0) {
        output[neuron] = partial[0];
    }
}
