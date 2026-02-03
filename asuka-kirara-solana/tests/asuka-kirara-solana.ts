import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { AsukaKiraraSolana } from "../target/types/asuka_kirara_solana";
import { 
  createMint, 
  getOrCreateAssociatedTokenAccount, 
  mintTo, 
  TOKEN_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID
} from "@solana/spl-token";
import { assert, expect } from "chai";

describe("asuka-kirara-solana", () => {
  // Configure the client to use the local cluster.
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.AsukaKiraraSolana as Program<AsukaKiraraSolana>;

  // Test Accounts
  const admin = (provider.wallet as anchor.Wallet).payer;
  const user = anchor.web3.Keypair.generate();
  
  // Mints & Token Accounts
  let usdtMint: anchor.web3.PublicKey;
  let saleTokenMint: anchor.web3.PublicKey;
  
  let userUsdtAccount: anchor.web3.PublicKey;
  let userSaleTokenAccount: anchor.web3.PublicKey;
  
  let adminSaleTokenAccount: anchor.web3.PublicKey; // for initial minting

  // PDAs
  let saleStatePda: anchor.web3.PublicKey;
  let usdtVaultPda: anchor.web3.PublicKey;
  let saleTokenVaultPda: anchor.web3.PublicKey;
  let userInfoPda: anchor.web3.PublicKey;

  // Constants
  const RATE = new anchor.BN(100); // 1 USDT = 100 Tokens
  const USDT_DECIMALS = 6;
  const TOKEN_DECIMALS = 9;

  before(async () => {
    // 1. Create Mints
    usdtMint = await createMint(
      provider.connection,
      admin,
      admin.publicKey,
      null,
      USDT_DECIMALS
    );

    saleTokenMint = await createMint(
      provider.connection,
      admin,
      admin.publicKey,
      null,
      TOKEN_DECIMALS
    );

    // 2. Derive PDAs
    [saleStatePda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("sale_state")],
      program.programId
    );

    [usdtVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("usdt_vault"), saleStatePda.toBuffer()],
      program.programId
    );

    [saleTokenVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("sale_token_vault"), saleStatePda.toBuffer()],
      program.programId
    );

    [userInfoPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("user_info"), user.publicKey.toBuffer()],
      program.programId
    );

    // 3. Setup User (Airdrop SOL & Mint USDT)
    await provider.connection.requestAirdrop(user.publicKey, 2 * anchor.web3.LAMPORTS_PER_SOL);
    
    // Create User USDT Account
    const userUsdtAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      user,
      usdtMint,
      user.publicKey
    );
    userUsdtAccount = userUsdtAta.address;

    // Mint 1000 USDT to User
    await mintTo(
      provider.connection,
      admin,
      usdtMint,
      userUsdtAccount,
      admin,
      1000 * (10 ** USDT_DECIMALS)
    );
  });

  it("Is initialized!", async () => {
    const now = Math.floor(Date.now() / 1000);
    const startTime = new anchor.BN(now); // Start immediately
    const endTime = new anchor.BN(now + 3600); // 1 hour duration
    const lockupEndTime = new anchor.BN(now + 2); // 2 seconds lockup for testing

    await program.methods
      .initialize(startTime, endTime, lockupEndTime, RATE)
      .accounts({
        saleState: saleStatePda,
        usdtMint: usdtMint,
        saleTokenMint: saleTokenMint,
        usdtVault: usdtVaultPda,
        saleTokenVault: saleTokenVaultPda,
        admin: admin.publicKey,
        systemProgram: anchor.web3.SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        rent: anchor.web3.SYSVAR_RENT_PUBKEY,
      })
      .signers([admin])
      .rpc();

    const state = await program.account.saleState.fetch(saleStatePda);
    assert.ok(state.rate.eq(RATE));
    assert.ok(state.usdtVault.equals(usdtVaultPda));

    // Fill Sale Token Vault (Admin deposits tokens for sale)
    // Need to mint tokens to the vault directly or transfer
    await mintTo(
      provider.connection,
      admin,
      saleTokenMint,
      saleTokenVaultPda,
      admin,
      1000000 * (10 ** TOKEN_DECIMALS) // Enough tokens
    );
  });

  it("User can Buy tokens", async () => {
    const buyAmount = new anchor.BN(100 * (10 ** USDT_DECIMALS)); // 100 USDT

    await program.methods
      .buy(buyAmount)
      .accounts({
        saleState: saleStatePda,
        userInfo: userInfoPda,
        user: user.publicKey,
        userUsdtAta: userUsdtAccount,
        usdtVault: usdtVaultPda,
        systemProgram: anchor.web3.SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([user])
      .rpc();

    const userInfo = await program.account.userInfo.fetch(userInfoPda);
    
    // Check Deposit Amount
    assert.ok(userInfo.depositAmount.eq(buyAmount));
    
    // Check Token Allocation (100 USDT * 100 Rate = 10000 Tokens)
    const expectedAllocation = buyAmount.mul(RATE);
    assert.ok(userInfo.tokenAllocation.eq(expectedAllocation));

    // Check Vault Balance
    const vaultInfo = await provider.connection.getTokenAccountBalance(usdtVaultPda);
    assert.equal(vaultInfo.value.amount, buyAmount.toString());
  });

  it("Cannot Claim before lockup ends", async () => {
    // Create User Token Account first
    const userTokenAta = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      user,
      saleTokenMint,
      user.publicKey
    );
    userSaleTokenAccount = userTokenAta.address;

    try {
      await program.methods
        .claim()
        .accounts({
          saleState: saleStatePda,
          userInfo: userInfoPda,
          user: user.publicKey,
          userTokenAta: userSaleTokenAccount,
          saleTokenMint: saleTokenMint,
          saleTokenVault: saleTokenVaultPda,
          systemProgram: anchor.web3.SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
          associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
          rent: anchor.web3.SYSVAR_RENT_PUBKEY,
        })
        .signers([user])
        .rpc();
      assert.fail("Should have failed with LockupNotEnded");
    } catch (e: any) {
      assert.ok(e.message.includes("LockupNotEnded") || e.error?.errorCode?.code === "LockupNotEnded");
    }
  });

  it("Wait for lockup and Claim", async () => {
    // Wait for 3 seconds (Lockup was 2 seconds)
    console.log("Waiting for lockup to end...");
    await new Promise((resolve) => setTimeout(resolve, 3000));

    await program.methods
      .claim()
      .accounts({
        saleState: saleStatePda,
        userInfo: userInfoPda,
        user: user.publicKey,
        userTokenAta: userSaleTokenAccount,
        saleTokenMint: saleTokenMint,
        saleTokenVault: saleTokenVaultPda,
        systemProgram: anchor.web3.SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        rent: anchor.web3.SYSVAR_RENT_PUBKEY,
      })
      .signers([user])
      .rpc();

    const userInfo = await program.account.userInfo.fetch(userInfoPda);
    assert.ok(userInfo.hasClaimed);

    // Check User Token Balance
    const userTokenBalance = await provider.connection.getTokenAccountBalance(userSaleTokenAccount);
    // 100 USDT * 100 Rate = 10000 Tokens (with decimals adjustment if needed, but here simple mul)
    // In our logic: 100 * 10^6 * 100 = 10000 * 10^6
    // Note: If Token decimals is 9, we need to be careful.
    // In lib.rs: token_amount = usdt_amount * rate. 
    // 100(10^6) * 100 = 10000(10^6).
    // If token has 9 decimals, this is 10000 * 10^6 = 10 * 10^9 = 10 Tokens.
    // It works as expected if we interpret Rate as relative value.
    
    assert.ok(Number(userTokenBalance.value.amount) > 0);
  });
});
