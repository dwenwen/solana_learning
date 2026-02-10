/**
 * Blueshift Anchor Escrow - 去中心化代币托管交换程序
 * 
 * 这是一个基于Anchor框架的Solana智能合约，实现了安全的代币托管交换功能。
 * 该程序允许两个用户在没有信任的情况下进行代币交换，创建了一个数字保险箱机制。
 * 
 * 核心功能：
 * 1. Make（创建托管）：Maker定义交易条款，将代币A存入保险库
 * 2. Take（接受托管）：Taker接受条款，转移代币B给Maker，获得代币A
 * 3. Refund（退款）：Maker取消交易，取回存入的代币A
 * 
 * 安全特性：
 * - 使用PDA（程序派生地址）确保资金安全
 * - 多重验证机制防止恶意操作
 * - 自动关闭账户返还租金
 * 
 * 基于Anchor框架0.31.0+版本，支持自定义discriminator
 */

use anchor_lang::prelude::*;

// 模块化代码组织，提高可维护性和可读性
mod state;        // 数据状态定义
mod errors;       // 错误处理
mod instructions; // 指令实现

use instructions::*;

// 程序ID - 按照要求设置为指定的222...222
// 注意：这是跳过了ID检查的打包版本
declare_id!("22222222222222222222222222222222222222222222");

#[program]
pub mod blueshift_anchor_escrow {
    use super::*;
    
    /**
     * Make指令 - 创建代币托管
     * 
     * 功能：Maker创建托管订单，定义交易条款并锁定代币A
     * discriminator: 0
     * 
     * 参数：
     * - seed: 随机种子，用于生成唯一的PDA地址
     * - receive: Maker希望获得的代币B数量
     * - amount: Maker存入的代币A数量
     * 
     * 安全性：
     * - 验证金额大于0
     * - 使用PDA确保托管账户唯一性
     * - 通过CPI调用SPL-Token程序进行转账
     */
    #[instruction(discriminator = 0)]
    pub fn make(ctx: Context<Make>, seed: u64, receive: u64, amount: u64) -> Result<()> {
        instructions::make::handler(ctx, seed, receive, amount)
    }
    
    /**
     * Take指令 - 接受代币托管
     * 
     * 功能：Taker接受Maker的条款，完成代币交换
     * discriminator: 1
     * 
     * 流程：
     * 1. Taker转移代币B给Maker
     * 2. 使用PDA签名从保险库转移代币A给Taker
     * 3. 关闭保险库和托管账户，返还租金
     * 
     * 安全性：
     * - 验证Maker身份和代币铸造地址
     * - 使用PDA签名确保资金安全转移
     * - 自动清理账户状态
     */
    #[instruction(discriminator = 1)]
    pub fn take(ctx: Context<Take>) -> Result<()> {
        instructions::take::handler(ctx)
    }
    
    /**
     * Refund指令 - 退款代币托管
     * 
     * 功能：Maker取消交易，取回存入的代币A
     * discriminator: 2
     * 
     * 流程：
     * 1. 使用PDA签名从保险库转移代币A给Maker
     * 2. 关闭保险库和托管账户，返还租金
     * 
     * 安全性：
     * - 仅Maker可以调用此指令
     * - 验证Maker身份和代币铸造地址
     * - 确保资金安全返回
     */
    #[instruction(discriminator = 2)]
    pub fn refund(ctx: Context<Refund>) -> Result<()> {
        instructions::refund::handler(ctx)
    }
}