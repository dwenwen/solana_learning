use solana_program_test::*;
use solana_sdk::{
    pubkey::Pubkey,
    signature::Keypair,
    signer::Signer,
    transaction::Transaction,
    instruction::{Instruction, AccountMeta},
    system_program,
};
use std::mem::size_of;

#[tokio::test]
async fn test_vault_deposit_and_withdraw() {
    let program_id = Pubkey::new_unique();
    let user = Keypair::new();
    
    let mut program_test = ProgramTest::new("blueshift_vault", program_id, processor!(blueshift_vault::process_instruction));
    program_test.add_account(user.pubkey(), solana_sdk::account::Account {
        lamports: 100_000_000, // 0.1 SOL
        data: vec![],
        owner: system_program::ID,
        executable: false,
        rent_epoch: 0,
    });
    
    let (mut banks_client, payer, recent_blockhash) = program_test.start().await;
    
    // 派生PDA
    let vault_seeds = [b"vault", user.pubkey().as_ref()];
    let (vault_pubkey, _vault_bump) = Pubkey::find_program_address(&vault_seeds, &program_id);
    
    // 测试存款
    let deposit_amount = 1_000_000; // 0.001 SOL
    let mut deposit_data = vec![0]; // 指令类型: 存款
    deposit_data.extend_from_slice(&deposit_amount.to_le_bytes());
    
    let deposit_instruction = Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(user.pubkey(), true),
            AccountMeta::new(vault_pubkey, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
        data: deposit_data,
    };
    
    let deposit_tx = Transaction::new_signed_with_payer(
        &[deposit_instruction],
        Some(&payer.pubkey()),
        &[&payer, &user],
        recent_blockhash,
    );
    
    banks_client.process_transaction(deposit_tx).await.unwrap();
    
    // 验证存款后余额
    let vault_account = banks_client.get_account(vault_pubkey).await.unwrap().unwrap();
    assert!(vault_account.lamports >= deposit_amount);
    
    // 测试取款
    let withdraw_amount = 500_000; // 0.0005 SOL
    let mut withdraw_data = vec![1]; // 指令类型: 取款
    withdraw_data.extend_from_slice(&withdraw_amount.to_le_bytes());
    
    let withdraw_instruction = Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(user.pubkey(), true),
            AccountMeta::new(vault_pubkey, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
        data: withdraw_data,
    };
    
    let withdraw_tx = Transaction::new_signed_with_payer(
        &[withdraw_instruction],
        Some(&payer.pubkey()),
        &[&payer, &user],
        recent_blockhash,
    );
    
    banks_client.process_transaction(withdraw_tx).await.unwrap();
    
    // 验证取款后余额
    let vault_account_after = banks_client.get_account(vault_pubkey).await.unwrap().unwrap();
    assert!(vault_account_after.lamports >= deposit_amount - withdraw_amount);
}