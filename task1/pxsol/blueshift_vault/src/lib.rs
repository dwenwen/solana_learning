#![no_std] // 不使用标准库，适用于 Solana 链上环境

use pinocchio::{
    entrypoint,           // 程序入口点宏
    nostd_panic_handler,  // no_std 环境下的 panic 处理器
    error::ProgramError,  // 程序错误类型
    Address,              // 地址类型
    AccountView,          // 账户视图类型
    ProgramResult,        // 程序执行结果类型
};

// 声明程序入口点
entrypoint!(process_instruction);
// 声明 panic 处理器
nostd_panic_handler!();

// 导入指令模块
pub mod instructions;
pub use instructions::*;

/// 程序 ID: 22222222222222222222222222222222222222222222
/// 这是程序在 Solana 网络上的唯一标识符
pub const ID: Address = Address::new_from_array([
    0x0f, 0x1e, 0x6b, 0x14, 0x21, 0xc0, 0x4a, 0x07,
    0x04, 0x31, 0x26, 0x5c, 0x19, 0xc5, 0xbb, 0xee,
    0x19, 0x92, 0xba, 0xe8, 0xaf, 0xd1, 0xcd, 0x07,
    0x8e, 0xf8, 0xaf, 0x70, 0x47, 0xdc, 0x11, 0xf7,
]);

/// 程序入口点函数
/// 当交易调用此程序时，Solana 运行时会调用这个函数
/// 
/// 参数:
/// - _program_id: 程序 ID（未使用，因为我们有常量 ID）
/// - accounts: 交易中传入的账户数组
/// - instruction_data: 指令数据，包含要执行的操作和参数
/// 
/// 返回: ProgramResult - 成功返回 Ok(())，失败返回 Err(ProgramError)
fn process_instruction(
    _program_id: &Address,
    accounts: &[AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    // 解析指令数据的第一个字节作为指令类型判别器
    match instruction_data.split_first() {
        // 如果第一个字节是 0，执行存款指令
        Some((Deposit::DISCRIMINATOR, data)) => {
            // 尝试从剩余数据和账户创建 Deposit 结构体，然后处理
            Deposit::try_from((data, accounts))?.process()
        },
        // 如果第一个字节是 1，执行取款指令
        Some((Withdraw::DISCRIMINATOR, _)) => {
            // 取款不需要额外数据，只需要账户信息
            Withdraw::try_from(accounts)?.process()
        },
        // 如果指令类型无效，返回错误
        _ => Err(ProgramError::InvalidInstructionData),
    }
}