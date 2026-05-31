// This is the skeleton for the CUDA implementation

use crate::cnn::*;
//use rustacuda::function::BlockSize;
use rustacuda::function::{BlockSize, GridSize};
use rustacuda::launch;
//use rustacuda::memory::DeviceBox;
use rustacuda::memory::{DeviceBox, DeviceBuffer};
use rustacuda::prelude::*;
use std::error::Error;
use std::ffi::CString;



// Fields need to be ordered this way so the DeviceBoxes are
// dropped before the Context. Otherwise the drop will panic.

pub struct CudaContext {
    conv_layer: DeviceBox<ConvLayer>,
    output_layer: DeviceBox<OutputLayer>,
    module: Module,
    stream: Stream,
    _context: Context,
}

impl CudaContext {
    pub fn init(cnn: &Cnn) -> Result<Self, Box<dyn Error>> {
        rustacuda::init(CudaFlags::empty())?;
        let device = Device::get_device(0)?;
        let _context = Context::create_and_push(
            ContextFlags::MAP_HOST | ContextFlags::SCHED_AUTO, device
        )?;
        let ptx = CString::new(include_str!("../kernel/kernel.ptx"))?;
        let module = Module::load_from_string(&ptx)?;
        let stream = Stream::new(StreamFlags::NON_BLOCKING, None)?;
        let conv_layer = DeviceBox::new(&cnn.conv_layer)?;
        let output_layer = DeviceBox::new(&cnn.output_layer)?;
        Ok(CudaContext { conv_layer, output_layer, module, stream, _context })
    }

    pub fn compute(&mut self, input: &InputMatrix) -> Result<OutputVec, Box<dyn Error>> {
        let mut d_input = DeviceBox::new(input)?;
        let mut d_conv_output: DeviceBuffer<f64> =
            unsafe { DeviceBuffer::uninitialized(CONV_LAYER_SIZE * CONV_OUT_DIM * CONV_OUT_DIM)? };
        let mut d_output: DeviceBuffer<f64> =
            unsafe { DeviceBuffer::uninitialized(OUT_LAYER_SIZE)? };

        unsafe {
            let stream = &self.stream;
            let conv_layer_ptr = self.conv_layer.as_device_ptr();
            let output_layer_ptr = self.output_layer.as_device_ptr();

            let conv_fn = self.module.get_function(&CString::new("convolution")?)?;
            launch!(conv_fn<<<GridSize::xy(CONV_LAYER_SIZE as u32, CONV_OUT_DIM as u32), BlockSize::x(CONV_OUT_DIM as u32), 0, stream>>>(
                d_input.as_device_ptr(),
                conv_layer_ptr,
                d_conv_output.as_device_ptr()
            ))?;

            let relu_fn = self.module.get_function(&CString::new("relu")?)?;
            let total = (CONV_LAYER_SIZE * CONV_OUT_DIM * CONV_OUT_DIM) as u32;
            let block = 256u32;
            let grid = (total + block - 1) / block;
            launch!(relu_fn<<<GridSize::x(grid), BlockSize::x(block), 0, stream>>>(
                d_conv_output.as_device_ptr()
            ))?;

            let out_fn = self.module.get_function(&CString::new("output_layer")?)?;
            launch!(out_fn<<<GridSize::x(OUT_LAYER_SIZE as u32), BlockSize::x(256), 0, stream>>>(
                d_conv_output.as_device_ptr(),
                output_layer_ptr,
                d_output.as_device_ptr()
            ))?;
        }

        self.stream.synchronize()?;

        let mut output = OutputVec([0.0f64; OUT_LAYER_SIZE]);
        d_output.copy_to(&mut output.0)?;
        Ok(output)
    }
}
