extern crate solana_program;

use solana_program::sysvar::Sysvar;

solana_program::entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &solana_program::pubkey::Pubkey,
    accounts: &[solana_program::account_info::AccountInfo],
    data: &[u8],
) -> solana_program::entrypoint::ProgramResult{
    // solana_program::msg!("Hello, Solana program!");
    // Ok(())
    let accounts_iter = &mut  accounts.iter();
    let account_user = solana_program::account_info::next_account_info(accounts_iter)?;
    let account_data = solana_program::account_info::next_account_info(accounts_iter)?;
    let _ = solana_program::account_info::next_account_info(accounts_iter)?;
    let _ = solana_program::account_info::next_account_info(accounts_iter)?;

    let rent_exemption1 = solana_program::rent::Rent::get()?.minimum_balance(data.len());

    // let rent_exemption = solana_program::rent::Rent::get()?.minimum_balance(data.len());
    let bump_seed = solana_program::pubkey::Pubkey::find_program_address(
        &[&account_user.key.to_bytes()],
        program_id
    ).1;

    if **account_data.try_borrow_lamports().unwrap() == 0{
        solana_program::program::invoke_signed(
            &solana_program::system_instruction::create_account(
                account_user.key,
                account_data.key,
                rent_exemption1,
                data.len() as u64,
                program_id,
            ),
            accounts, 
            &[&[&account_user.key.to_bytes(), &[bump_seed]]],
        )?;
        account_data.data.borrow_mut().copy_from_slice(data);
        return Ok(());
    }

    // fund the data account to let it rent exemption
    if rent_exemption1 > account_data.lamports(){
        solana_program::program::invoke(
            &solana_program::system_instruction::transfer(
                account_user.key, 
                account_data.key, 
                rent_exemption1-account_data.lamports(),
            ),
            accounts,
        )?;
    }

    // withdraw excess funds and return them to users. Since the funds in the pda account belong to the program,
    // we do not need to use instructions to transfer them here,

    if rent_exemption1 < account_data.lamports(){
        **account_user.lamports.borrow_mut() = account_user.lamports() + account_data.lamports() - rent_exemption1;
        **account_data.lamports.borrow_mut() = rent_exemption1;
    }

    // Realloc space.
    account_data.realloc(data.len(),  false)?;

    // Overwrite old data with new data.
    account_data.data.borrow_mut().copy_from_slice(data);

    
        Ok(())
    }

