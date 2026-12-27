use std::time::Instant;

use super::*;
use crate::framework::reachability::{Links, Marks, Pass};

// cite: art heap.h#kDefaultTargetUtilization, kDefaultMinFree, kDefaultMaxFree, kDefaultHeapGrowthMultiplier
const TARGET_UTILIZATION: f64 = 0.75;
const MIN_FREE_BYTES: usize = 512 * 1024;
const MAX_FREE_BYTES: usize = 2 * 1024 * 1024;
const HEAP_GROWTH_MULTIPLIER: usize = 2;

// cite: art heap.cc#GrowForUtilization
pub(in crate::dex_run) fn next_collection_bytes(live_bytes: usize) -> usize {
    let growth = (live_bytes as f64 * (1.0 / TARGET_UTILIZATION - 1.0)) as usize;
    live_bytes + growth.clamp(MIN_FREE_BYTES, MAX_FREE_BYTES) * HEAP_GROWTH_MULTIPLIER
}

impl DexProgram {
    // cite: art heap.cc#CollectGarbageInternal
    pub(super) fn collect_garbage_if_due(&self) {
        let due = {
            let heap = self.runtime.heap.borrow();
            crate::collection_check::enabled() || heap.used_bytes() >= heap.collect_at_bytes
        };
        if due {
            self.collect_garbage();
        }
        let package_vms: Vec<_> = self
            .runtime
            .framework
            .app
            .borrow()
            .package_vms
            .values()
            .cloned()
            .collect();
        for vm in package_vms {
            vm.collect_garbage_if_due();
        }
    }

    pub(super) fn collect_garbage(&self) {
        let started = Instant::now();
        crate::dex_interpreter::scan_interned_text();
        crate::utf16_text::forget_all();

        let mut links = Links::default();
        self.visit_tables(&mut Pass::Mark(&mut links));
        self.link_soft_references(&mut links);
        let marks = self.mark(links);
        self.visit_tables(&mut Pass::Sweep(&marks));

        let mut heap = self.runtime.heap.borrow_mut();
        let used_before = heap.used_bytes();
        let freed = heap.release_unmarked(&marks);
        heap.collect_at_bytes = next_collection_bytes(heap.used_bytes());
        if trace::enabled("gc") {
            trace::event(
                "gc",
                format!(
                    "freed={freed} live={} slots={} bytes={used_before}->{} took_us={}",
                    heap.instance_fields.object_count(),
                    heap.instance_fields.slot_count(),
                    heap.used_bytes(),
                    started.elapsed().as_micros(),
                ),
            );
        }
    }

    fn visit_tables(&self, pass: &mut Pass<'_>) {
        let DexRuntimeState {
            heap,
            vm,
            framework,
        } = &self.runtime;
        heap.borrow_mut().visit(pass);
        vm.borrow_mut().visit(pass);
        framework.visit(pass);
    }

    // cite: art reference_processor.cc#ForwardSoftReferences
    fn link_soft_references(&self, links: &mut Links) {
        let heap = self.runtime.heap.borrow();
        for (number, referent) in self
            .runtime
            .framework
            .collections
            .borrow()
            .weak_reference_values
            .iter_ids()
        {
            let Some(class_descriptor) = heap.instance_fields.object_class_rc(number) else {
                continue;
            };
            let reference = DexValue::Object(DexObjectRef {
                id: number,
                class_descriptor,
            });
            if self.value_matches_type(&reference, "Ljava/lang/ref/SoftReference;") {
                links.link(number, referent);
            }
        }
    }

    // cite: art mark_sweep.cc#MarkReachableObjects, ProcessMarkStack
    fn mark(&self, mut links: Links) -> Marks {
        let owned = links.owned_ranges();
        let heap = self.runtime.heap.borrow();
        let mut marks = Marks::with_slots(heap.instance_fields.slot_count());
        let mut pending = std::mem::take(&mut links.roots);
        while let Some(number) = pending.pop() {
            if !heap.is_current(number) || !marks.insert(number) {
                continue;
            }
            heap.held_by(number, &mut pending);
            if let Some(range) = owned.get(&number) {
                pending.extend(links.owned_numbers(range.clone()));
            }
        }
        marks
    }
}
