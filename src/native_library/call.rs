const INTEGER_REGISTERS: usize = 6;
const FLOAT_REGISTERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeArgument {
    Integer(u64),
    Floating(u64),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NativeReturn {
    pub(crate) integer: u64,
    pub(crate) floating: u64,
}

#[repr(C)]
struct Frame {
    function: usize,
    integers: [u64; INTEGER_REGISTERS],
    floats: [u64; FLOAT_REGISTERS],
    stack: *const u64,
    stack_length: usize,
    integer_return: u64,
    floating_return: u64,
}

std::arch::global_asm!(
    "fenestra_call_sysv64:",
    "push rbp",
    "mov rbp, rsp",
    "push rbx",
    "push r12",
    "mov rbx, rdi",
    "mov r12, [rbx+120]",
    "mov rcx, [rbx+128]",
    "mov rax, rcx",
    "shl rax, 3",
    "sub rsp, rax",
    "and rsp, -16",
    "xor eax, eax",
    "2:",
    "cmp rax, rcx",
    "jae 3f",
    "mov rdx, [r12+rax*8]",
    "mov [rsp+rax*8], rdx",
    "inc rax",
    "jmp 2b",
    "3:",
    "movq xmm0, qword ptr [rbx+56]",
    "movq xmm1, qword ptr [rbx+64]",
    "movq xmm2, qword ptr [rbx+72]",
    "movq xmm3, qword ptr [rbx+80]",
    "movq xmm4, qword ptr [rbx+88]",
    "movq xmm5, qword ptr [rbx+96]",
    "movq xmm6, qword ptr [rbx+104]",
    "movq xmm7, qword ptr [rbx+112]",
    "mov rdi, [rbx+8]",
    "mov rsi, [rbx+16]",
    "mov rdx, [rbx+24]",
    "mov rcx, [rbx+32]",
    "mov r8, [rbx+40]",
    "mov r9, [rbx+48]",
    "mov eax, 8",
    "call qword ptr [rbx]",
    "mov [rbx+136], rax",
    "movq qword ptr [rbx+144], xmm0",
    "lea rsp, [rbp-16]",
    "pop r12",
    "pop rbx",
    "pop rbp",
    "ret",
);

extern "sysv64" {
    fn fenestra_call_sysv64(frame: *mut Frame);
}

pub(super) unsafe fn call(function: usize, arguments: &[NativeArgument]) -> NativeReturn {
    let mut integers = [0; INTEGER_REGISTERS];
    let mut floats = [0; FLOAT_REGISTERS];
    let (mut integer_count, mut float_count) = (0, 0);
    let mut stack = Vec::new();
    for argument in arguments {
        match *argument {
            NativeArgument::Integer(value) if integer_count < INTEGER_REGISTERS => {
                integers[integer_count] = value;
                integer_count += 1;
            }
            NativeArgument::Floating(value) if float_count < FLOAT_REGISTERS => {
                floats[float_count] = value;
                float_count += 1;
            }
            NativeArgument::Integer(value) | NativeArgument::Floating(value) => stack.push(value),
        }
    }
    let mut frame = Frame {
        function,
        integers,
        floats,
        stack: stack.as_ptr(),
        stack_length: stack.len(),
        integer_return: 0,
        floating_return: 0,
    };
    unsafe { fenestra_call_sysv64(&mut frame) };
    NativeReturn {
        integer: frame.integer_return,
        floating: frame.floating_return,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: art art_method.h#Invoke
    #[test]
    fn arguments_reach_registers_and_stack_in_system_v_order() {
        extern "sysv64" fn mix(
            a: u64,
            b: u64,
            c: u64,
            d: u64,
            e: u64,
            f: u64,
            g: u64,
            h: u64,
            x: f64,
            y: f32,
        ) -> u64 {
            [a, b, c, d, e, f, g, h]
                .iter()
                .fold(0, |digits, value| digits * 10 + value)
                * 100
                + (x * 10.0) as u64
                + y as u64
        }
        let mut arguments: Vec<NativeArgument> = (1..=8).map(NativeArgument::Integer).collect();
        arguments.push(NativeArgument::Floating(2.5f64.to_bits()));
        arguments.push(NativeArgument::Floating(u64::from(3.0f32.to_bits())));
        let returned = unsafe { call(mix as *const () as usize, &arguments) };
        assert_eq!(returned.integer, 1_234_567_828);
    }
}
