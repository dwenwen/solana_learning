# Blueshift Vault - Pinocchio 金库程序

## 项目概述

这是一个使用 Pinocchio 框架开发的 Solana 链上程序，实现了一个简单但功能完整的 lamports 金库系统。用户可以安全地存储他们的资产（lamports），并且只有该用户本人可以在之后提取这些资产。

## 核心概念

### 什么是 Pinocchio？

Pinocchio 是一个零依赖的 Rust 库，专门用于创建 Solana 程序。它的特点是：
- **零拷贝设计**: 直接操作内存，减少计算单元消耗
- **最小化依赖**: 只依赖 Solana SDK 的核心类型
- **高性能**: 优化的二进制大小和执行效率
- **no_std 兼容**: 适用于链上环境

### 什么是 PDA (Program Derived Address)？

PDA 是 Solana 程序安全机制的核心：
- **确定性派生**: 基于种子和程序 ID 生成唯一地址
- **程序控制**: 只有派生程序才能代表 PDA 签名
- **无私钥**: PDA 没有对应的私钥，只能通过程序操作
- **安全保障**: 防止地址伪造和未授权访问

## 项目结构

```
blueshift_vault/
├── Cargo.toml                 # 项目配置和依赖
├── README.md                  # 项目文档（本文件）
├── src/
│   ├── lib.rs                 # 程序入口点和指令路由
│   └── instructions/
│       ├── mod.rs             # 指令模块导出
│       ├── deposit.rs         # 存款指令实现
│       └── withdraw.rs        # 取款指令实现
├── tests/
│   └── integration_test.rs    # 集成测试（需要额外依赖）
└── target/
    └── deploy/
        ├── blueshift_vault.so          # 编译后的程序二进制
        └── blueshift_vault-keypair.json # 程序密钥对
```

## 功能特性

### 1. 存款功能 (Deposit)
- **指令判别器**: `0`
- **功能**: 将 lamports 从用户账户转移到金库 PDA
- **验证**:
  - 用户必须是交易签名者
  - 金库必须由系统程序拥有
  - 金库当前余额必须为 0（防止重复存款）
  - 存款金额必须大于 0

### 2. 取款功能 (Withdraw)
- **指令判别器**: `1`
- **功能**: 将金库中的所有 lamports 转回给用户
- **验证**:
  - 用户必须是交易签名者
  - 金库必须由系统程序拥有
  - 金库必须有足够余额
  - 使用 PDA 签名授权转账

## 技术实现

### 指令处理流程

1. **入口点** (`lib.rs`):
   ```rust
   fn process_instruction(
       _program_id: &Address,
       accounts: &[AccountView],
       instruction_data: &[u8],
   ) -> ProgramResult
   ```

2. **指令路由**:
   - 解析第一个字节作为指令判别器
   - `0` → 存款指令
   - `1` → 取款指令

3. **结构化处理**:
   - 每个指令都有对应的结构体
   - 实现 `TryFrom` trait 进行数据验证
   - 实现 `process()` 方法执行业务逻辑

### 账户结构

#### 存款指令账户
```rust
pub struct DepositAccounts<'a> {
    pub owner: &'a AccountView, // 金库所有者（签名者）
    pub vault: &'a AccountView,  // 金库 PDA 账户
}
```

#### 取款指令账户
```rust
pub struct WithdrawAccounts<'a> {
    pub owner: &'a AccountView, // 金库所有者（签名者）
    pub vault: &'a AccountView,  // 金库 PDA 账户
    pub bumps: [u8; 1],         // PDA bump 种子
}
```

### 安全机制

1. **签名验证**: 确保只有账户所有者才能操作
2. **账户所有权验证**: 确保账户由正确的程序拥有
3. **余额检查**: 防止无效的存款/取款操作
4. **PDA 签名**: 使用程序派生地址进行授权

## 编译和部署

### 前置要求
- Rust 1.90.0+
- Solana CLI 3.0.6+
- Pinocchio 0.10.1

### 编译命令
```bash
# 标准编译
cargo build

# Solana BPF 编译（用于部署）
cargo build-sbf
```

### 部署文件
编译成功后，在 `target/deploy/` 目录下会生成：
- `blueshift_vault.so`: 程序二进制文件
- `blueshift_vault-keypair.json`: 程序密钥对

## 使用示例

### 存款交易
```rust
// 指令数据: [0, amount_bytes...]
let instruction_data = [
    0,  // 存款指令判别器
    // 8 字节的存款金额（小端序）
    0x40, 0x42, 0x0f, 0x00, 0x00, 0x00, 0x00, 0x00  // 1,000,000 lamports
];

// 账户数组
let accounts = [
    owner_account,    // 所有者账户（签名者）
    vault_pda,        // 金库 PDA 账户
    system_program,   // 系统程序
];
```

### 取款交易
```rust
// 指令数据: [1]
let instruction_data = [1];  // 取款指令判别器

// 账户数组
let accounts = [
    owner_account,    // 所有者账户（签名者）
    vault_pda,        // 金库 PDA 账户
    system_program,   // 系统程序
];
```

## 当前限制

### PDA 验证暂时禁用
由于 Pinocchio 0.10.1 版本的 API 限制，PDA 验证代码目前被注释：
```rust
// TODO: PDA 验证 - 需要找到正确的 API
// let (vault_key, _) = find_program_address(&[b"vault", owner.address().as_ref()], &crate::ID);
// if vault.address() != &vault_key {
//     return Err(ProgramError::InvalidSeeds);
// }
```

**影响**:
- 程序可以正常编译和运行
- 基本功能完整可用
- 缺少重要的安全验证

**解决方案**:
- 等待 Pinocchio 更新 API
- 或使用其他方式实现 PDA 验证

## 安全考虑

1. **PDA 验证**: 当前被禁用，需要在生产环境中修复
2. **重入攻击**: 通过账户状态检查防护
3. **权限控制**: 通过签名验证确保授权
4. **数据验证**: 严格验证所有输入参数

## 学习要点

### Pinocchio 特性
- 零拷贝内存访问
- 结构化指令处理
- 跨程序调用 (CPI)
- PDA 签名机制

### Solana 概念
- 程序派生地址 (PDA)
- 跨程序调用 (CPI)
- 账户模型
- 指令处理

### Rust 模式
- `TryFrom` trait 使用
- 错误处理
- 生命周期管理
- 模块组织

## 扩展建议

1. **多金库支持**: 支持用户创建多个不同用途的金库
2. **部分取款**: 允许取出指定金额而非全部
3. **访问控制**: 添加多签或委托访问功能
4. **利息计算**: 根据存款时间计算利息
5. **事件日志**: 添加程序日志记录重要操作

## 贡献指南

1. Fork 项目
2. 创建功能分支
3. 提交更改
4. 创建 Pull Request

## 许可证

本项目采用 MIT 许可证。

---

*这个项目是学习 Solana 程序开发和 Pinocchio 框架的绝佳示例。通过研究代码和文档，你可以深入理解 Solana 的核心概念和最佳实践。*