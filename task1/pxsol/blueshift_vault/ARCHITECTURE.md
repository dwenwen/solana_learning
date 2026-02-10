# Blueshift Vault 技术架构文档

## 架构概览

```
┌─────────────────────────────────────────────────────────────┐
│                    Solana 运行时环境                          │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────────┐    ┌─────────────────┐                │
│  │   用户账户       │    │   金库 PDA      │                │
│  │  (Owner)        │    │   (Vault)       │                │
│  │                 │    │                 │                │
│  │ • 签名者         │◄──►│ • 存储 lamports │                │
│  │ • 支付 gas      │    │ • 程序控制       │                │
│  └─────────────────┘    └─────────────────┘                │
│           │                       ▲                        │
│           │                       │                        │
│           ▼                       │                        │
│  ┌─────────────────────────────────────────────────────────┐ │
│  │            Blueshift Vault 程序                         │ │
│  │                                                         │ │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐     │ │
│  │  │ 入口点       │  │ 存款指令     │  │ 取款指令     │     │ │
│  │  │ lib.rs      │  │ deposit.rs  │  │ withdraw.rs │     │ │
│  │  │             │  │             │  │             │     │ │
│  │  │ • 指令路由   │─►│ • 账户验证   │  │ • PDA 签名   │     │ │
│  │  │ • 错误处理   │  │ • 数据解析   │  │ • 余额转移   │     │ │
│  │  └─────────────┘  │ • CPI 调用   │  │ • CPI 调用   │     │ │
│  │                   └─────────────┘  └─────────────┘     │ │
│  └─────────────────────────────────────────────────────────┘ │
│                           │                                 │
│                           ▼                                 │
│  ┌─────────────────────────────────────────────────────────┐ │
│  │                 系统程序                                 │ │
│  │                                                         │ │
│  │  • 账户创建                                              │ │
│  │  • Lamports 转移                                        │ │
│  │  • 账户所有权管理                                         │ │
│  └─────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## 数据流架构

### 存款流程
```
用户发起存款交易
        │
        ▼
┌─────────────────┐
│ 1. 指令解析      │ ← instruction_data[0] = 0
│   - 判别器: 0    │ ← amount: u64 (8 bytes)
│   - 金额解析     │
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 2. 账户验证      │ ← accounts[0] = owner (signer)
│   - 签名检查     │ ← accounts[1] = vault (writable)
│   - 所有权验证   │ ← accounts[2] = system_program
│   - 余额检查     │
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 3. PDA 验证      │ ← seeds: ["vault", owner_pubkey]
│   - 地址派生     │ ← program_id: VAULT_PROGRAM_ID
│   - 地址匹配     │ ← (目前被注释)
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 4. CPI 调用      │ ← Transfer { from: owner, to: vault, lamports }
│   - 系统程序     │ ← invoke() 执行转账
│   - 转账执行     │
└─────────────────┘
        │
        ▼
    存款完成
```

### 取款流程
```
用户发起取款交易
        │
        ▼
┌─────────────────┐
│ 1. 指令解析      │ ← instruction_data[0] = 1
│   - 判别器: 1    │ ← 无额外数据
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 2. 账户验证      │ ← accounts[0] = owner (signer)
│   - 签名检查     │ ← accounts[1] = vault (writable)
│   - 所有权验证   │ ← accounts[2] = system_program
│   - 余额检查     │
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 3. PDA 验证      │ ← seeds: ["vault", owner_pubkey]
│   - 地址派生     │ ← program_id: VAULT_PROGRAM_ID
│   - Bump 获取    │ ← (目前使用固定值)
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 4. PDA 签名      │ ← seeds: ["vault", owner_pubkey, bump]
│   - 种子构建     │ ← Signer::from(&seeds)
│   - 签名者创建   │
└─────────────────┘
        │
        ▼
┌─────────────────┐
│ 5. CPI 调用      │ ← Transfer { from: vault, to: owner, lamports }
│   - 系统程序     │ ← invoke_signed(&signers) 执行转账
│   - 签名转账     │
└─────────────────┘
        │
        ▼
    取款完成
```

## 模块架构

### lib.rs - 程序入口点
```rust
// 职责：
// 1. 程序入口点定义
// 2. 指令路由和分发
// 3. 全局错误处理
// 4. 程序 ID 定义

fn process_instruction(
    _program_id: &Address,
    accounts: &[AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    // 指令判别器解析
    match instruction_data.split_first() {
        Some((0, data)) => Deposit::try_from((data, accounts))?.process(),
        Some((1, _)) => Withdraw::try_from(accounts)?.process(),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
```

### deposit.rs - 存款指令
```rust
// 架构组件：
// 1. DepositAccounts<'a>     - 账户结构
// 2. DepositInstructionData  - 指令数据
// 3. Deposit<'a>             - 完整指令结构

// 数据验证流水线：
// Raw Data → TryFrom → Validated Struct → Process → Result

impl<'a> TryFrom<&'a [AccountView]> for DepositAccounts<'a> {
    // 账户验证逻辑
}

impl<'a> TryFrom<&'a [u8]> for DepositInstructionData {
    // 数据验证逻辑
}

impl<'a> Deposit<'a> {
    pub fn process(&mut self) -> ProgramResult {
        // 业务逻辑执行
    }
}
```

### withdraw.rs - 取款指令
```rust
// 架构组件：
// 1. WithdrawAccounts<'a>  - 账户结构（包含 PDA bump）
// 2. Withdraw<'a>          - 完整指令结构

// PDA 签名流水线：
// Seeds → Signer → invoke_signed → Transfer

impl<'a> Withdraw<'a> {
    pub fn process(&mut self) -> ProgramResult {
        // PDA 签名种子构建
        let seeds = [
            Seed::from(b"vault"),
            Seed::from(self.accounts.owner.address().as_ref()),
            Seed::from(&self.accounts.bumps),
        ];
        
        // 签名者创建和 CPI 调用
        let signers = [Signer::from(&seeds)];
        Transfer { /* ... */ }.invoke_signed(&signers)?;
    }
}
```

## 安全架构

### 多层验证机制
```
┌─────────────────────────────────────────────────────────────┐
│                     安全验证层级                              │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────────┐  第1层：Solana 运行时验证                │
│  │ 运行时验证       │  • 程序 ID 验证                         │
│  │                 │  • 账户权限检查                         │
│  │ • 签名验证       │  • 交易格式验证                         │
│  │ • 账户权限       │                                        │
│  │ • 程序调用       │                                        │
│  └─────────────────┘                                        │
│           │                                                 │
│           ▼                                                 │
│  ┌─────────────────┐  第2层：程序级别验证                     │
│  │ 程序验证         │  • 指令判别器检查                       │
│  │                 │  • 账户数量验证                         │
│  │ • 指令解析       │  • 数据格式验证                         │
│  │ • 账户检查       │                                        │
│  │ • 数据验证       │                                        │
│  └─────────────────┘                                        │
│           │                                                 │
│           ▼                                                 │
│  ┌─────────────────┐  第3层：业务逻辑验证                     │
│  │ 业务验证         │  • 签名者身份确认                       │
│  │                 │  • 账户所有权检查                       │
│  │ • 权限检查       │  • 余额充足性验证                       │
│  │ • 状态验证       │  • 操作合法性检查                       │
│  │ • 逻辑约束       │                                        │
│  └─────────────────┘                                        │
│           │                                                 │
│           ▼                                                 │
│  ┌─────────────────┐  第4层：PDA 安全验证 (目前禁用)          │
│  │ PDA 验证         │  • 地址派生验证                         │
│  │                 │  • 种子匹配检查                         │
│  │ • 地址验证       │  • Bump 种子验证                        │
│  │ • 种子检查       │  • 程序授权确认                         │
│  │ • 签名授权       │                                        │
│  └─────────────────┘                                        │
└─────────────────────────────────────────────────────────────┘
```

### 攻击向量分析

#### 1. 账户替换攻击
**风险**: 恶意用户传入错误的 vault 账户
**防护**: PDA 验证（目前禁用）
**状态**: ⚠️ 高风险

#### 2. 重入攻击
**风险**: 在 CPI 调用过程中重新进入程序
**防护**: 账户状态检查，原子操作
**状态**: ✅ 已防护

#### 3. 权限提升攻击
**风险**: 非所有者尝试操作他人金库
**防护**: 签名验证，账户所有权检查
**状态**: ✅ 已防护

#### 4. 数据注入攻击
**风险**: 恶意构造的指令数据
**防护**: 严格的数据验证和类型检查
**状态**: ✅ 已防护

## 性能架构

### 计算单元优化
```rust
// Pinocchio 零拷贝优势：
// 1. 直接内存访问，无需序列化/反序列化
// 2. 最小化内存分配
// 3. 编译时优化

// 传统方式 (Anchor):
// AccountInfo → 反序列化 → 结构体 → 处理 → 序列化
// 消耗: ~1000-2000 CU

// Pinocchio 方式:
// AccountView → 直接访问 → 处理
// 消耗: ~500-1000 CU
```

### 内存布局优化
```rust
// 零拷贝结构体设计
pub struct DepositAccounts<'a> {
    pub owner: &'a AccountView, // 引用，无拷贝
    pub vault: &'a AccountView,  // 引用，无拷贝
}

// 生命周期管理
// 'a 确保引用在整个处理过程中有效
// 避免不必要的数据拷贝
```

## 错误处理架构

### 错误分类体系
```rust
// 1. 系统级错误
ProgramError::NotEnoughAccountKeys     // 账户数量不足
ProgramError::InvalidAccountOwner      // 账户所有者错误

// 2. 权限错误
ProgramError::MissingRequiredSignature // 缺少必需签名
ProgramError::InvalidSeeds             // PDA 种子错误

// 3. 业务逻辑错误
ProgramError::InsufficientFunds        // 余额不足
ProgramError::InvalidInstructionData   // 指令数据无效
ProgramError::AccountAlreadyInitialized // 账户已初始化

// 4. 状态错误
// 通过业务逻辑检查防止无效状态转换
```

### 错误传播机制
```rust
// 使用 ? 操作符进行错误传播
// 从底层验证到顶层处理的完整错误链

TryFrom::try_from(accounts)?  // 账户验证错误
    .process()?               // 处理逻辑错误
        .invoke()?            // CPI 调用错误
```

## 扩展架构设计

### 模块化扩展点
```rust
// 1. 新指令类型
pub enum InstructionType {
    Deposit = 0,
    Withdraw = 1,
    // 扩展点：
    PartialWithdraw = 2,  // 部分取款
    SetDelegate = 3,      // 设置委托
    TransferOwnership = 4, // 转移所有权
}

// 2. 账户类型扩展
pub struct VaultAccount {
    pub owner: Address,
    pub delegate: Option<Address>,
    pub created_at: i64,
    pub last_accessed: i64,
    // 扩展字段...
}

// 3. 事件系统
pub struct VaultEvent {
    pub event_type: EventType,
    pub timestamp: i64,
    pub data: Vec<u8>,
}
```

### 升级策略
```rust
// 1. 版本化数据结构
pub struct VaultAccountV1 { /* ... */ }
pub struct VaultAccountV2 { /* ... */ }

// 2. 向后兼容处理
impl From<VaultAccountV1> for VaultAccountV2 {
    fn from(v1: VaultAccountV1) -> Self {
        // 迁移逻辑
    }
}

// 3. 渐进式升级
// 支持多版本并存，逐步迁移
```

## 测试架构

### 测试层级
```
┌─────────────────────────────────────────────────────────────┐
│                     测试金字塔                               │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────────┐  E2E 测试                              │
│  │ 端到端测试       │  • 完整交易流程                         │
│  │                 │  • 多用户场景                           │
│  │ • 真实网络       │  • 错误恢复                             │
│  │ • 完整流程       │                                        │
│  └─────────────────┘                                        │
│           ▲                                                 │
│  ┌─────────────────┐  集成测试                              │
│  │ 集成测试         │  • 指令组合                             │
│  │                 │  • 账户交互                             │
│  │ • 模拟环境       │  • CPI 调用                             │
│  │ • 多组件         │                                        │
│  └─────────────────┘                                        │
│           ▲                                                 │
│  ┌─────────────────┐  单元测试                              │
│  │ 单元测试         │  • 数据验证                             │
│  │                 │  • 错误处理                             │
│  │ • 函数级别       │  • 边界条件                             │
│  │ • 快速反馈       │                                        │
│  └─────────────────┘                                        │
└─────────────────────────────────────────────────────────────┘
```

---

*这个架构文档详细描述了 Blueshift Vault 程序的技术实现细节，包括数据流、安全机制、性能优化和扩展策略。通过理解这些架构设计，你可以更好地掌握 Solana 程序开发的最佳实践。*