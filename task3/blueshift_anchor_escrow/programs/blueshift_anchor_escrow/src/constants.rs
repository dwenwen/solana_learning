/**
 * 常量定义模块
 * 
 * 定义程序中使用的所有常量值。
 * 集中管理常量，便于维护和修改。
 * 
 * 设计原则：
 * - 使用有意义的常量名
 * - 提供清晰的注释说明用途
 * - 避免魔法数字，提高代码可读性
 */

use anchor_lang::prelude::*;

/**
 * PDA派生种子常量
 * 
 * 用途：
 * 1. 用于生成托管PDA地址：PDA = Pubkey::find_program_address([SEED.as_bytes(), maker.as_ref(), seed.to_le_bytes().as_ref()], program_id)
 * 2. 确保PDA的唯一性和可预测性
 * 3. 提供额外的安全层，防止恶意PDA生成
 * 
 * 设计选择：
 * - 使用"anchor"作为基础种子，标识程序来源
 * - 结合Maker公钥和随机种子，确保每个托管的唯一性
 * - 字符串常量便于调试和验证
 */
#[constant]
pub const SEED: &str = "anchor";