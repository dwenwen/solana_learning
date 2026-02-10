import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { BlueshiftAnchorEscrow } from "../target/types/blueshift_anchor_escrow";
import { PublicKey, Keypair } from "@solana/web3.js";
import { getAssociatedTokenAddress, getOrCreateAssociatedTokenAccount, createMint, mintTo } from "@solana/spl-token";

describe("blueshift_anchor_escrow", () => {
  // Configure the client to use the local cluster.
  anchor.setProvider(anchor.AnchorProvider.env());

  const program = anchor.workspace.blueshiftAnchorEscrow as Program<BlueshiftAnchorEscrow>;
  const provider = anchor.getProvider();
  
  // Test accounts
  const maker = anchor.web3.Keypair.generate();
  const taker = anchor.web3.Keypair.generate();
  
  // Test mints (we'll create these)
  let mintA: PublicKey;
  let mintB: PublicKey;
  
  // Test accounts
  let makerAtaA: PublicKey;
  let makerAtaB: PublicKey;
  let takerAtaA: PublicKey;
  let takerAtaB: PublicKey;
  
  // Escrow account
  let escrow: PublicKey;
  let vault: PublicKey;
  
  const seed = new anchor.BN(12345);
  const amount = new anchor.BN(1000);
  const receive = new anchor.BN(2000);

  it("Setup test environment", async () => {
    // Airdrop SOL to test accounts
    await provider.connection.requestAirdrop(maker.publicKey, 10 * anchor.web3.LAMPORTS_PER_SOL);
    await provider.connection.requestAirdrop(taker.publicKey, 10 * anchor.web3.LAMPORTS_PER_SOL);
    
    // Wait for airdrop confirmation
    await new Promise(resolve => setTimeout(resolve, 2000));
    
    // Create test mints
    console.log("Creating test mints...");
    
    // Create mint A
    mintA = await createMint(
      provider.connection,
      maker, // payer
      maker.publicKey, // mint authority
      null, // freeze authority
      9 // decimals
    );
    
    // Create mint B
    mintB = await createMint(
      provider.connection,
      maker, // payer
      maker.publicKey, // mint authority
      null, // freeze authority
      9 // decimals
    );
    
    console.log("Mint A:", mintA.toString());
    console.log("Mint B:", mintB.toString());
    
    // Get ATA addresses and create them if needed
    const makerAtaAAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      maker, // payer
      mintA,
      maker.publicKey
    );
    makerAtaA = makerAtaAAccount.address;
    
    // Mint some tokens to maker's ATA A for testing
    await mintTo(
      provider.connection,
      maker, // payer
      mintA,
      makerAtaA,
      maker.publicKey, // mint authority
      10000 * Math.pow(10, 9) // 10000 tokens
    );
    
    console.log("Test environment setup complete");
    console.log("Maker ATA A:", makerAtaA.toString());
  });

  it("Create escrow", async () => {
    // Calculate PDAs
    [escrow] = PublicKey.findProgramAddressSync(
      [Buffer.from("escrow"), maker.publicKey.toBuffer(), seed.toArrayLike(Buffer, "le", 8)],
      program.programId
    );
    
    // Vault is an Associated Token Account, so we don't need to calculate its PDA
    // It will be derived from mintA and escrow
    vault = await getAssociatedTokenAddress(mintA, escrow, true);
    
    console.log("Creating escrow...");
    console.log("Escrow:", escrow.toString());
    console.log("Vault:", vault.toString());
    console.log("Maker ATA A:", makerAtaA.toString());
    
    try {
      const tx = await program.methods
        .make(seed, receive, amount)
        .accounts({
          maker: maker.publicKey,
          escrow: escrow,
          mintA: mintA,
          mintB: mintB,
          makerAtaA: makerAtaA,
          vault: vault,
          associatedTokenProgram: anchor.utils.token.ASSOCIATED_PROGRAM_ID,
          tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .signers([maker])
        .rpc();
      
      console.log("Escrow created successfully!");
      console.log("Transaction signature:", tx);
    } catch (error) {
      console.error("Error creating escrow:", error);
      throw error;
    }
  });

  it("Take escrow", async () => {
    console.log("Taking escrow...");
    
    // Get or create ATA addresses
    const takerAtaAAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      taker, // payer
      mintA,
      taker.publicKey
    );
    takerAtaA = takerAtaAAccount.address;
    
    const takerAtaBAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      taker, // payer
      mintB,
      taker.publicKey
    );
    takerAtaB = takerAtaBAccount.address;
    
    const makerAtaBAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      taker, // payer
      mintB,
      maker.publicKey
    );
    makerAtaB = makerAtaBAccount.address;
    
    console.log("Taker ATA A:", takerAtaA.toString());
    console.log("Taker ATA B:", takerAtaB.toString());
    console.log("Maker ATA B:", makerAtaB.toString());
    
    // Mint some tokens to taker's ATA B for testing (taker needs to pay maker)
    await mintTo(
      provider.connection,
      maker, // payer (maker pays for the transaction)
      mintB,
      takerAtaB,
      maker.publicKey, // mint authority (maker is the mint authority)
      receive.toNumber() // amount from escrow
    );
    
    console.log("Minted", receive.toString(), "tokens to taker's ATA B");
    
    try {
      const tx = await program.methods
        .take()
        .accounts({
          taker: taker.publicKey,
          maker: maker.publicKey,
          escrow: escrow,
          mintA: mintA,
          mintB: mintB,
          vault: vault,
          takerAtaA: takerAtaA,
          takerAtaB: takerAtaB,
          makerAtaB: makerAtaB,
          associatedTokenProgram: anchor.utils.token.ASSOCIATED_PROGRAM_ID,
          tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .signers([taker])
        .rpc();
      
      console.log("Escrow taken successfully!");
      console.log("Transaction signature:", tx);
    } catch (error) {
      console.error("Error taking escrow:", error);
      throw error;
    }
  });

  it("Refund escrow (alternative test)", async () => {
    // Create a new escrow for refund test
    const refundSeed = new anchor.BN(54321);
    const [refundEscrow] = PublicKey.findProgramAddressSync(
      [Buffer.from("escrow"), maker.publicKey.toBuffer(), refundSeed.toArrayLike(Buffer, "le", 8)],
      program.programId
    );
    
    // Vault is an Associated Token Account, so we don't need to calculate its PDA
    const refundVault = await getAssociatedTokenAddress(mintA, refundEscrow, true);
    
    console.log("Creating escrow for refund test...");
    console.log("Refund Escrow:", refundEscrow.toString());
    console.log("Refund Vault:", refundVault.toString());
    
    // Create escrow
    try {
      await program.methods
        .make(refundSeed, receive, amount)
        .accounts({
          maker: maker.publicKey,
          escrow: refundEscrow,
          mintA: mintA,
          mintB: mintB,
          makerAtaA: makerAtaA,
          vault: refundVault,
          associatedTokenProgram: anchor.utils.token.ASSOCIATED_PROGRAM_ID,
          tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .signers([maker])
        .rpc();
      
      console.log("Escrow created for refund test!");
      
      // Now refund it
      console.log("Refunding escrow...");
      
      const refundTx = await program.methods
        .refund()
        .accounts({
          maker: maker.publicKey,
          escrow: refundEscrow,
          mintA: mintA,
          vault: refundVault,
          makerAtaA: makerAtaA,
          associatedTokenProgram: anchor.utils.token.ASSOCIATED_PROGRAM_ID,
          tokenProgram: anchor.utils.token.TOKEN_PROGRAM_ID,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .signers([maker])
        .rpc();
      
      console.log("Escrow refunded successfully!");
      console.log("Refund transaction signature:", refundTx);
    } catch (error) {
      console.error("Error in refund test:", error);
      throw error;
    }
  });
});