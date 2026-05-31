
# Rubric

## 1. Kernel Workings, Correctness & Performance (8 marks)

### A. Technical Explanation of Kernel Design (5 marks)
- Explains how the input matrix is processed through the **Convolution**, **ReLU**, and **Output** layers on the GPU.
- Describes the **parallelization strategy** for each stage.
- Details the **reduction strategy** (e.g., divide‑and‑conquer).
- Describes **thread/block indexing logic**.

### B. Correctness Verification (1.5 marks)
- Explicitly states that **compare.py** was used to verify CUDA vs CPU output consistency.
- Acknowledges that results will **not be bit‑identical** but must be within the script’s tolerance.
- Notes the importance of using **double precision** (`double` in CUDA‑C).

### C. Performance Discussion (1.5 marks)
- Reads and interprets the program’s reported **“actual work” microsecond timing** for CPU vs GPU execution.
- Comments on whether the CUDA version is faster and explains **why**.

---

## 2. cuda.rs & Kernel Coordination (8 marks)

### A. Memory Coordination Between Rust and CUDA (3 marks)
- Describes how **DeviceBuffer**, **DeviceBox**, or slices are used to allocate GPU memory.
- Explains host → device and device → host memory transfers.
- Details how CNN layer parameters (filters, convolution results, etc.) are **packaged and passed** to kernels.

### B. Execution Configuration & Kernel Launch Mechanics (3 marks)
- Explains how **grid size** and **block size** are computed (e.g., block size of 256, grid = ceil(n/256)).
- References the typical execution configuration: `(grid, block, shared_mem = 0, stream)`.

### C. Safety, Streams & Synchronization (2 marks)
- Shows where synchronization (`stream.synchronize()`) is used and **why**.
- Discusses the need for `unsafe`.

---

## 3. Clarity & Structure (4 marks)

### A. Required Structure & Formatting (2 marks)
- A clear, informative **Pull Request title** under 80 characters.
- A brief **Summary** paragraph describing the work.
- **3–5 paragraphs** of technical details (as required).
- Log placed in **commit-log/message.md**.

### B. Writing Quality & Professionalism (2 marks)
- Clear, coherent, and free of contradictions.
- Technically precise with consistent terminology.
