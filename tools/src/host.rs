//! Exercise the actual wasm32 binary with typed Wasmtime exports.
//! Tests and benchmarks share this host independently of both Bokeh adapters.
use std::sync::OnceLock;
use wasmtime::{Engine, Instance, Memory, Module, Store, TypedFunc};

type Shape = (i32, i32, i32, i32, i32);

pub struct Host {
    store: Store<()>,
    memory: Memory,
    #[cfg(test)]
    set_limits: TypedFunc<(u32, u32, u32), ()>,
    setup: TypedFunc<Shape, i32>,
    levels: TypedFunc<i32, i32>,
    run: TypedFunc<i32, i32>,
}

impl Host {
    fn module() -> &'static Module {
        static MODULE: OnceLock<Module> = OnceLock::new();
        MODULE.get_or_init(|| {
            let path = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../target/wasm32-unknown-unknown/release/contour.wasm"
            );
            Module::from_file(&Engine::default(), path)
                .expect("Build the release wasm32 kernel first")
        })
    }

    pub fn load() -> Self {
        let module = Self::module();
        assert_eq!(module.imports().count(), 0);
        let mut store = Store::new(module.engine(), ());
        let instance = Instance::new(&mut store, module, &[]).unwrap();
        let version = instance
            .get_typed_func::<(), i32>(&mut store, "abi_version")
            .unwrap();
        assert_eq!(version.call(&mut store, ()).unwrap(), 1);
        Self {
            memory: instance.get_memory(&mut store, "memory").unwrap(),
            #[cfg(test)]
            set_limits: instance.get_typed_func(&mut store, "set_limits").unwrap(),
            setup: instance.get_typed_func(&mut store, "setup").unwrap(),
            levels: instance.get_typed_func(&mut store, "levels").unwrap(),
            run: instance.get_typed_func(&mut store, "run").unwrap(),
            store,
        }
    }

    pub fn setup(&mut self, shape: Shape) -> i32 {
        self.setup.call(&mut self.store, shape).unwrap()
    }

    pub fn run(&mut self, flags: i32) -> i32 {
        self.run.call(&mut self.store, flags).unwrap()
    }

    pub fn thresholds(&mut self, values: &[f64]) {
        let addr = self
            .levels
            .call(&mut self.store, values.len() as i32)
            .unwrap();
        assert!(addr > 0);
        self.write(addr as u32, &floats(values));
    }

    pub fn write(&mut self, addr: u32, bytes: &[u8]) {
        self.memory
            .write(&mut self.store, addr as usize, bytes)
            .unwrap();
    }

    pub fn words<const N: usize>(&self, addr: i32) -> [u32; N] {
        assert!(addr > 0);
        let bytes = self.read::<4>(addr as u32, N);
        std::array::from_fn(|i| u32::from_le_bytes(bytes[i]))
    }

    fn read<const N: usize>(&self, addr: u32, n: usize) -> &[[u8; N]] {
        let start = addr as usize;
        assert!(start.is_multiple_of(N));
        self.memory.data(&self.store)[start..start + n * N]
            .as_chunks()
            .0
    }
}

fn floats(values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests;
