/**
 * 退款指令模块
 * 
 * 该模块实现了退款功能，允许Maker取消托管并取回存入的代币。
 * 当Maker不想继续等待交易，或者需要取回资金时，可以调用此指令。
 * 
 * 核心功能：
 * 1. 验证Maker身份和托管状态
 * 2. 将保险库中的所有代币A返还给Maker
 * 3. 关闭托管账户和保险库，清理状态
 * 
 * 安全特性：
 * - 仅限Maker操作，防止恶意退款
 * - 原子性操作，确保资金安全
 * - 自动清理，防止状态残留
 * 
 * 使用场景：
 * - Maker改变主意，不想继续交易
 * - 长时间无人接收，需要回收资金
 * - 发现交易条款设置错误
 */

use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, close_account, Mint, TokenAccount, TokenInterface, TransferChecked, CloseAccount}
};
use crate::state::Escrow;
use crate::errors::EscrowError;

/**
 * 退款指令的账户结构
 * 
 * 该结构体定义了退款所需的所有账户，包括：
 * - Maker签名者账户（必须提供签名）
 * - 托管账户（用于验证所有权和状态）
 * - 代币相关账户（铸造地址、保险库、Maker接收账户）
 * - 系统程序账户
 * 
 * 安全验证：
 * - 验证Maker身份（必须是托管的创建者）
 * - 验证代币类型匹配
 * - 确保保险库账户的所有权正确
 */
#[derive(Accounts)]
pub struct Refund<'info> {
    /**
     * Maker签名者账户
     * 
     * 要求：
     * - 必须提供有效签名
     * - 账户状态可变（用于支付交易费用）
     * - 必须是托管的创建者
     * 
     * 作用：
     * - 授权退款操作
     * - 接收退还的代币A
     * - 接收托管账户关闭时的租金返还
     */
    #[account(mut)]
    pub maker: Signer<'info>,
    
    /**
     * 托管账户
     * 
     * 验证约束：
     * - 使用正确的PDA种子进行验证
     * - 验证Maker身份（has_one = maker）
     * - 验证代币A铸造地址（has_one = mint_a）
     * - 交易完成后自动关闭，租金返还给Maker
     * 
     * 注意：使用Box包装大结构体，优化栈内存使用
     */
    #[account(
        mut,
        close = maker,
        seeds = [b"escrow", maker.key().as_ref(), escrow.seed.to_le_bytes().as_ref()],
        bump = escrow.bump,
        has_one = maker @ EscrowError::InvalidMaker,
        has_one = mint_a @ EscrowError::InvalidMintA,
    )]
    pub escrow: Box<Account<'info, Escrow>>,
    
    /// 代币相关账户
    /**
     * 代币A铸造地址
     * 
     * 用于验证保险库和Maker接收账户的代币类型
     */
    pub mint_a: Box<InterfaceAccount<'info, Mint>>,
    
    /**
     * 代币保险库账户
     * 
     * 要求：
     * - 状态可变（用于转账）
     * - 关联到代币A铸造地址
     * - 托管账户作为所有者
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 存储Maker之前存入的代币A
     * - 在退款过程中全部返还给Maker
     * - 交易完成后自动关闭
     */
    #[account(
        mut,
        associated_token::mint = mint_a,
        associated_token::authority = escrow,
        associated_token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    
    /**
     * Maker的代币A账户
     * 
     * 要求：
     * - 状态可变（用于接收转账）
     * - 关联到代币A铸造地址
     * - Maker作为所有者
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 接收从保险库退还的代币A
     * - 作为转账的目标账户
     * 
     * 自动初始化：
     * - 如不存在则自动创建关联代币账户
     * - 由Maker支付创建费用
     * - 支持标准代币程序和2022代币程序
     */
    #[account(
        init_if_needed,
        payer = maker,
        associated_token::mint = mint_a,
        associated_token::authority = maker,
        associated_token::token_program = token_program
    )]
    pub maker_ata_a: Box<InterfaceAccount<'info, TokenAccount>>,
    
    /// 程序账户
    /**
     * 关联代币程序
     * 
     * 用于管理关联代币账户
     */
    pub associated_token_program: Program<'info, AssociatedToken>,
    
    /**
     * 代币程序接口
     * 
     * 支持标准代币程序和2022代币程序
     * 用于执行代币转账和关闭账户操作
     */
    pub token_program: Interface<'info, TokenInterface>,
    
    /**
     * 系统程序
     * 
     * 用于创建新账户和转移SOL
     */
    pub system_program: Program<'info, System>,
}

impl<'info> Refund<'info> {
    /**
     * 从保险库提取代币A并关闭账户
     * 
     * 功能：
     * 1. 使用PDA签名从保险库转移所有代币A给Maker
     * 2. 关闭保险库账户，将租金返还给Maker
     * 3. 清理所有相关状态
     * 
     * 执行流程：
     * - 生成PDA签名种子
     * - 转移保险库中的所有代币A给Maker
     * - 关闭保险库账户
     * 
     * 安全特性：
     * - 使用PDA签名，无需私钥
     * - 转移全部余额，确保资金完全返还
     * - 自动关闭账户，清理状态并返还租金
     * 
     * 注意：退款操作会完全关闭托管和保险库
     */
    fn withdraw_and_close_vault(&mut self) -> Result<()> {
        // 创建PDA签名种子，用于授权保险库操作
        let maker_key = self.maker.key();
        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            maker_key.as_ref(),
            &self.escrow.seed.to_le_bytes()[..],
            &[self.escrow.bump],
        ]];
        
        // 转移代币A（保险库 -> Maker），返还全部余额
        transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.vault.to_account_info(),
                    to: self.maker_ata_a.to_account_info(),
                    mint: self.mint_a.to_account_info(),
                    authority: self.escrow.to_account_info(),
                },
                &signer_seeds,
            ),
            self.vault.amount,  // 转移保险库中的全部余额
            self.mint_a.decimals,
        )?;
        
        // 关闭保险库账户，租金返还给Maker
        close_account(CpiContext::new_with_signer(
            self.token_program.to_account_info(),
            CloseAccount {
                account: self.vault.to_account_info(),
                authority: self.escrow.to_account_info(),
                destination: self.maker.to_account_info(),
            },
            &signer_seeds,
        ))?;
        Ok(())
    }
}

/**
 * 退款指令的处理函数
 * 
 * 该函数实现了退款的完整逻辑，允许Maker取消托管并取回资金。
 * 使用自定义discriminator = 2，确保指令调用的正确性。
 * 
 * 执行流程：
 * 1. 验证Maker身份（通过账户约束自动完成）
 * 2. 从保险库提取所有代币A给Maker
 * 3. 关闭保险库和托管账户，清理状态
 * 
 * 安全特性：
 * - 仅限Maker操作，防止恶意退款
 * - 原子性操作，确保资金安全
 * - 自动状态清理，防止账户残留
 * 
 * 参数：
 * - ctx: 指令上下文，包含所有账户信息
 * 
 * 返回值：
 * - Ok(())：成功完成退款
 * - Err：任何验证失败或操作错误都会导致交易回滚
 * 
 * 使用限制：
 * - 仅当托管未被接收时可以退款
 * - 必须提供Maker的有效签名
 * - 保险库中必须有可退还的代币
 * 
 * 注意：退款操作会完全关闭托管和保险库，不可逆转
 */
pub fn handler(ctx: Context<Refund>) -> Result<()> {
    // 从保险库提取所有代币A给Maker，并关闭保险库和托管账户
    ctx.accounts.withdraw_and_close_vault()?;
    
    Ok(())
}