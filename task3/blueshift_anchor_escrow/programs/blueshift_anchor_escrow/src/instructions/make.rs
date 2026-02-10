/**
 * 创建托管指令模块
 * 
 * 该模块实现了创建新托管的功能，允许用户发起代币交换提议。
 * Maker可以指定要交换的两种代币类型、期望接收的数量以及要存入的数量。
 * 
 * 核心功能：
 * 1. 创建托管账户并初始化状态
 * 2. 创建代币保险库并接收Maker的存款
 * 3. 验证交易参数的有效性
 * 
 * 安全特性：
 * - 使用PDA确保托管账户的唯一性和安全性
 * - 验证所有输入参数的有效性
 * - 原子性操作，确保状态一致性
 */

use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked}
};
use crate::state::Escrow;
use crate::errors::EscrowError;

/**
 * 创建托管指令的账户结构
 * 
 * 该结构体定义了创建托管所需的所有账户，包括：
 * - 签名者账户（Maker）
 * - 托管账户（PDA生成）
 * - 代币相关账户（铸造地址、代币账户、保险库）
 * - 系统程序账户
 * 
 * 安全验证：
 * - 所有账户都经过严格的验证约束
 * - 使用PDA确保托管账户的唯一性
 * - 验证代币账户的所有权和关联关系
 */
#[derive(Accounts)]
#[instruction(seed: u64)]
pub struct Make<'info> {
    /**
     * Maker签名者账户
     * 
     * 要求：
     * - 必须提供有效签名
     * - 账户状态可变（用于支付交易费用）
     * 
     * 作用：
     * - 授权创建托管
     * - 支付账户创建费用
     * - 存入代币A
     */
    #[account(mut)]
    pub maker: Signer<'info>,
    
    /**
     * 托管账户（PDA生成）
     * 
     * 初始化参数：
     * - 由Maker支付创建费用
     * - 空间大小：8字节（discriminator）+ Escrow结构体大小
     * - 种子：[b"escrow", maker公钥, seed值]
     * - 自动生成bump值
     * 
     * 安全特性：
     * - PDA确保地址可预测且不可伪造
     * - 种子包含Maker信息，确保每个用户可创建多个托管
     * - 使用escrow前缀，避免与其他PDA冲突
     */
    #[account(
        init,
        payer = maker,
        space = 8 + Escrow::INIT_SPACE,
        seeds = [b"escrow", maker.key().as_ref(), seed.to_le_bytes().as_ref()],
        bump,
    )]
    pub escrow: Account<'info, Escrow>,
    
    /// 代币相关账户
    /**
     * 代币A铸造地址
     * 
     * 要求：
     * - 必须是有效的代币铸造账户
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 定义要交换出的代币类型
     * - 用于验证保险库账户的正确性
     */
    #[account(
        mint::token_program = token_program
    )]
    pub mint_a: InterfaceAccount<'info, Mint>,
    
    /**
     * 代币B铸造地址
     * 
     * 要求：
     * - 必须是有效的代币铸造账户
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 定义期望接收的代币类型
     * - 用于验证Taker代币账户的正确性
     */
    #[account(
        mint::token_program = token_program
    )]
    pub mint_b: InterfaceAccount<'info, Mint>,
    
    /**
     * Maker的代币A账户
     * 
     * 要求：
     * - 状态可变（用于转账）
     * - 关联到代币A铸造地址
     * - Maker必须是账户所有者
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 存储Maker要交换出的代币A
     * - 作为转账的源账户
     */
    #[account(
        mut,
        associated_token::mint = mint_a,
        associated_token::authority = maker,
        associated_token::token_program = token_program
    )]
    pub maker_ata_a: InterfaceAccount<'info, TokenAccount>,
    
    /**
     * 代币保险库账户
     * 
     * 初始化参数：
     * - 由Maker支付创建费用
     * - 关联到代币A铸造地址
     * - 托管账户作为所有者（PDA签名）
     * - 使用指定的代币程序
     * 
     * 安全特性：
     * - 托管账户作为所有者，确保只有程序可以控制
     * - PDA可以签名，支持无密钥操作
     * - 与托管账户生命周期绑定
     */
    #[account(
        init,
        payer = maker,
        associated_token::mint = mint_a,
        associated_token::authority = escrow,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    
    /// 程序账户
    /**
     * 关联代币程序
     * 
     * 用于创建和管理关联代币账户
     */
    pub associated_token_program: Program<'info, AssociatedToken>,
    
    /**
     * 代币程序接口
     * 
     * 支持标准代币程序和2022代币程序
     * 用于执行代币转账操作
     */
    pub token_program: Interface<'info, TokenInterface>,
    
    /**
     * 系统程序
     * 
     * 用于创建新账户和转移SOL
     */
    pub system_program: Program<'info, System>,
}

impl<'info> Make<'info> {
    /**
     * 初始化托管账户数据
     * 
     * 功能：
     * 1. 创建并设置Escrow结构体的所有字段
     * 2. 存储交易条款和参与者信息
     * 3. 缓存PDA bump值用于后续验证
     * 
     * 参数：
     * - seed: 随机种子，用于PDA派生
     * - receive: Maker期望接收的代币B数量
     * - bump: PDA bump值，用于签名验证
     * 
     * 注意：使用set_inner方法直接设置账户数据，避免多次序列化
     */
    fn populate_escrow(&mut self, seed: u64, receive: u64, bump: u8) -> Result<()> {
        self.escrow.set_inner(Escrow {
            seed,
            maker: self.maker.key(),
            mint_a: self.mint_a.key(),
            mint_b: self.mint_b.key(),
            receive,
            bump,
        });
        Ok(())
    }
    
    /**
     * 执行代币存款
     * 
     * 功能：
     * 1. 将Maker的代币A转移到保险库账户
     * 2. 使用转账检查确保安全性
     * 3. 验证代币的小数位数
     * 
     * 参数：
     * - amount: 要存入的代币A数量
     * 
     * 安全特性：
     * - 使用transfer_checked验证代币元数据
     * - 确保正确的授权和账户关系
     * - 验证小数位数防止精度错误
     * 
     * 注意：这是一个CPI调用，会触发代币程序的转账逻辑
     */
    fn deposit_tokens(&self, amount: u64) -> Result<()> {
        transfer_checked(
            CpiContext::new(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.maker_ata_a.to_account_info(),
                    mint: self.mint_a.to_account_info(),
                    to: self.vault.to_account_info(),
                    authority: self.maker.to_account_info(),
                },
            ),
            amount,
            self.mint_a.decimals,
        )?;
        Ok(())
    }
}

/**
 * 创建托管指令的处理函数
 * 
 * 该函数实现了创建新托管的完整逻辑，包括参数验证、状态初始化和代币转账。
 * 使用自定义discriminator = 0，确保指令调用的正确性。
 * 
 * 执行流程：
 * 1. 验证输入参数的有效性（数量必须大于0）
 * 2. 初始化托管账户，存储交易条款
 * 3. 执行代币转账，将Maker的代币A存入保险库
 * 
 * 参数：
 * - ctx: 指令上下文，包含所有账户信息
 * - seed: 随机种子，用于PDA派生和唯一性
 * - receive: Maker期望接收的代币B数量（交易条款）
 * - amount: Maker要存入的代币A数量
 * 
 * 返回值：
 * - Ok(())：成功创建托管
 * - Err：参数无效或其他错误
 * 
 * 错误处理：
 * - InvalidAmount：receive或amount为0
 * - 其他Anchor框架错误（如账户验证失败）
 * 
 * 安全特性：
 * - 严格的参数验证，防止无效交易
 * - 原子性操作，确保状态一致性
 * - 使用PDA确保托管账户安全
 */
pub fn handler(ctx: Context<Make>, seed: u64, receive: u64, amount: u64) -> Result<()> {
    // 验证交易数量有效性，防止无意义交易
    require_gt!(receive, 0, EscrowError::InvalidAmount);
    require_gt!(amount, 0, EscrowError::InvalidAmount);
    
    // 初始化托管账户，存储交易条款和参与者信息
    ctx.accounts.populate_escrow(seed, receive, ctx.bumps.escrow)?;
    
    // 执行代币存款，将Maker的代币A转移到保险库
    ctx.accounts.deposit_tokens(amount)?;
    
    Ok(())
}