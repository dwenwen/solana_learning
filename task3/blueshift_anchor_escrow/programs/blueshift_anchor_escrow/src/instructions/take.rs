/**
 * 接收托管指令模块
 * 
 * 该模块实现了接收现有托管的功能，允许Taker完成代币交换。
 * Taker支付指定的代币B数量，换取保险库中的代币A。
 * 
 * 核心功能：
 * 1. 验证托管状态和交易条款
 * 2. 将Taker的代币B转移给Maker
 * 3. 将保险库中的代币A转移给Taker
 * 4. 关闭托管账户和保险库，清理状态
 * 
 * 安全特性：
 * - 严格的账户验证，确保交易正确性
 * - 原子性操作，要么全部成功要么全部失败
 * - 自动清理，防止状态残留
 */

use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, close_account, Mint, TokenAccount, TokenInterface, TransferChecked, CloseAccount}
};
use crate::state::Escrow;
use crate::errors::EscrowError;

/**
 * 接收托管指令的账户结构
 * 
 * 该结构体定义了接收托管所需的所有账户，包括：
 * - 交易双方账户（Taker和Maker）
 * - 托管账户（用于验证交易条款）
 * - 代币相关账户（铸造地址、代币账户、保险库）
 * - 系统程序账户
 * 
 * 安全验证：
 * - 验证托管账户的所有权和关联关系
 * - 确保代币账户的正确性和关联性
 * - 验证交易条款的完整性
 */
#[derive(Accounts)]
pub struct Take<'info> {
    /**
     * Taker签名者账户
     * 
     * 要求：
     * - 必须提供有效签名
     * - 账户状态可变（用于支付交易费用）
     * 
     * 作用：
     * - 授权接收托管
     * - 支付交易费用
     * - 提供代币B并接收代币A
     */
    #[account(mut)]
    pub taker: Signer<'info>,
    
    /**
     * Maker系统账户
     * 
     * 要求：
     * - 账户状态可变（用于接收租金返还）
     * - 必须是托管的创建者
     * 
     * 作用：
     * - 接收Taker支付的代币B
     * - 接收托管账户关闭时的租金返还
     * - 验证托管的所有权
     */
    #[account(mut)]
    pub maker: SystemAccount<'info>,
    
    /**
     * 托管账户
     * 
     * 验证约束：
     * - 使用正确的PDA种子进行验证
     * - 验证Maker身份（has_one = maker）
     * - 验证代币A铸造地址（has_one = mint_a）
     * - 验证代币B铸造地址（has_one = mint_b）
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
        has_one = mint_b @ EscrowError::InvalidMintB,
    )]
    pub escrow: Box<Account<'info, Escrow>>,
    
    /// 代币相关账户
    /**
     * 代币A铸造地址
     * 
     * 用于验证保险库和Taker接收账户的代币类型
     */
    pub mint_a: Box<InterfaceAccount<'info, Mint>>,
    
    /**
     * 代币B铸造地址
     * 
     * 用于验证Taker支付和Maker接收账户的代币类型
     */
    pub mint_b: Box<InterfaceAccount<'info, Mint>>,
    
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
     * - 存储Maker存入的代币A
     * - 在接收过程中转移给Taker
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
     * Taker的代币A账户
     * 
     * 初始化参数：
     * - 如不存在则自动创建
     * - 由Taker支付创建费用
     * - 关联到代币A铸造地址
     * - Taker作为所有者
     * 
     * 作用：
     * - 接收从保险库转移的代币A
     */
    #[account(
        init_if_needed,
        payer = taker,
        associated_token::mint = mint_a,
        associated_token::authority = taker,
        associated_token::token_program = token_program
    )]
    pub taker_ata_a: Box<InterfaceAccount<'info, TokenAccount>>,
    
    /**
     * Taker的代币B账户
     * 
     * 要求：
     * - 状态可变（用于转账）
     * - 关联到代币B铸造地址
     * - Taker作为所有者
     * - 使用指定的代币程序
     * 
     * 作用：
     * - 存储Taker用于支付的代币B
     * - 作为转账的源账户
     */
    #[account(
        mut,
        associated_token::mint = mint_b,
        associated_token::authority = taker,
        associated_token::token_program = token_program
    )]
    pub taker_ata_b: Box<InterfaceAccount<'info, TokenAccount>>,
    
    /**
     * Maker的代币B账户
     * 
     * 初始化参数：
     * - 如不存在则自动创建
     * - 由Taker支付创建费用（作为交易成本的一部分）
     * - 关联到代币B铸造地址
     * - Maker作为所有者
     * 
     * 作用：
     * - 接收Taker支付的代币B
     */
    #[account(
        init_if_needed,
        payer = taker,
        associated_token::mint = mint_b,
        associated_token::authority = maker,
        associated_token::token_program = token_program
    )]
    pub maker_ata_b: Box<InterfaceAccount<'info, TokenAccount>>,
    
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

impl<'info> Take<'info> {
    /**
     * 将代币B从Taker转移给Maker
     * 
     * 功能：
     * 1. 执行Taker到Maker的代币B转账
     * 2. 转账数量为托管中指定的receive值
     * 3. 使用转账检查确保安全性
     * 
     * 安全特性：
     * - 使用transfer_checked验证代币元数据
     * - 确保正确的授权关系（Taker签名）
     * - 验证小数位数防止精度错误
     * 
     * 注意：这是交易的第一部分，Taker必须先支付代币B
     */
    fn transfer_to_maker(&mut self) -> Result<()> {
        transfer_checked(
            CpiContext::new(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.taker_ata_b.to_account_info(),
                    to: self.maker_ata_b.to_account_info(),
                    mint: self.mint_b.to_account_info(),
                    authority: self.taker.to_account_info(),
                },
            ),
            self.escrow.receive,
            self.mint_b.decimals,
        )?;
        Ok(())
    }
    
    /**
     * 从保险库提取代币A并关闭账户
     * 
     * 功能：
     * 1. 使用PDA签名从保险库转移所有代币A给Taker
     * 2. 关闭保险库账户，将租金返还给Maker
     * 3. 清理所有相关状态
     * 
     * 执行流程：
     * - 生成PDA签名种子
     * - 转移保险库中的所有代币A到Taker
     * - 关闭保险库账户
     * 
     * 安全特性：
     * - 使用PDA签名，无需私钥
     * - 转移全部余额，避免资金残留
     * - 自动关闭账户，清理状态
     * 
     * 注意：这是交易的第二部分，也是最后一步
     */
    fn withdraw_and_close_vault(&mut self) -> Result<()> {
        // 创建PDA签名种子，用于授权保险库操作
        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            self.maker.to_account_info().key.as_ref(),
            &self.escrow.seed.to_le_bytes()[..],
            &[self.escrow.bump],
        ]];
        
        // 转移代币A（保险库 -> Taker）
        transfer_checked(
            CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                TransferChecked {
                    from: self.vault.to_account_info(),
                    to: self.taker_ata_a.to_account_info(),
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
 * 接收托管指令的处理函数
 * 
 * 该函数实现了接收现有托管的完整逻辑，完成代币的原子性交换。
 * 使用自定义discriminator = 1，确保指令调用的正确性。
 * 
 * 执行流程：
 * 1. Taker支付代币B给Maker（按照托管指定的数量）
 * 2. 从保险库提取所有代币A给Taker
 * 3. 关闭保险库和托管账户，清理状态
 * 
 * 原子性保证：
 * - 如果任何一步失败，整个交易回滚
 * - Taker必须先支付代币B才能接收代币A
 * - 状态清理确保没有残留账户
 * 
 * 参数：
 * - ctx: 指令上下文，包含所有账户信息
 * 
 * 返回值：
 * - Ok(())：成功完成交换
 * - Err：任何步骤失败都会导致交易回滚
 * 
 * 安全特性：
 * - 原子性交换，避免部分执行
 * - 自动状态清理，防止账户残留
 * - 严格的账户验证，确保交易正确性
 * 
 * 注意：这是一个完整的交易流程，不能部分执行
 */
pub fn handler(ctx: Context<Take>) -> Result<()> {
    // Taker支付代币B给Maker，按照托管指定的数量
    ctx.accounts.transfer_to_maker()?;
    
    // 从保险库提取所有代币A给Taker，并关闭保险库
    ctx.accounts.withdraw_and_close_vault()?;
    
    Ok(())
}