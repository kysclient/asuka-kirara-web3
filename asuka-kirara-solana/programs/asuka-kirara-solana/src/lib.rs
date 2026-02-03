use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};
use anchor_spl::associated_token::AssociatedToken;

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

#[program]
pub mod asuka_kirara_solana {
    use super::*;

    /// 1. 세일 초기화 (관리자 전용)
    pub fn initialize(
        ctx: Context<Initialize>,
        start_time: i64,
        end_time: i64,
        lockup_end_time: i64,
        rate: u64, 
    ) -> Result<()> {
        let sale_state = &mut ctx.accounts.sale_state;
        
        require!(start_time < end_time, SaleError::InvalidTimeRange);
        require!(end_time <= lockup_end_time, SaleError::InvalidTimeRange);
        require!(rate > 0, SaleError::InvalidRate);

        sale_state.admin = ctx.accounts.admin.key();
        sale_state.usdt_mint = ctx.accounts.usdt_mint.key();
        sale_state.sale_token_mint = ctx.accounts.sale_token_mint.key();
        sale_state.usdt_vault = ctx.accounts.usdt_vault.key();
        sale_state.sale_token_vault = ctx.accounts.sale_token_vault.key();
        
        sale_state.start_time = start_time;
        sale_state.end_time = end_time;
        sale_state.lockup_end_time = lockup_end_time;
        sale_state.rate = rate;
        
        sale_state.total_sold_usdt = 0;
        sale_state.is_paused = false;
        sale_state.bump = ctx.bumps.sale_state;

        msg!("Sale Initialized: Start={}, End={}, Rate={}", start_time, end_time, rate);
        Ok(())
    }

    /// 2. 세일 정보 변경 (관리자 전용)
    /// 세일 기간, 락업 기간, 가격 등을 변경합니다.
    pub fn update_sale_params(
        ctx: Context<UpdateSaleParams>,
        start_time: i64,
        end_time: i64,
        lockup_end_time: i64,
        rate: u64,
    ) -> Result<()> {
        let sale_state = &mut ctx.accounts.sale_state;

        require!(start_time < end_time, SaleError::InvalidTimeRange);
        require!(end_time <= lockup_end_time, SaleError::InvalidTimeRange);
        require!(rate > 0, SaleError::InvalidRate);

        sale_state.start_time = start_time;
        sale_state.end_time = end_time;
        sale_state.lockup_end_time = lockup_end_time;
        sale_state.rate = rate;

        msg!("Sale Params Updated: Start={}, End={}, Rate={}", start_time, end_time, rate);
        Ok(())
    }

    /// 3. 비상 일시 중지/재개 (관리자 전용)
    pub fn set_pause(ctx: Context<AdminOnly>, pause: bool) -> Result<()> {
        let sale_state = &mut ctx.accounts.sale_state;
        sale_state.is_paused = pause;
        msg!("Sale Paused: {}", pause);
        Ok(())
    }

    /// 4. 자산 회수 (관리자 전용)
    /// 모금된 USDT 또는 잔여 판매 토큰을 관리자 지갑으로 인출합니다.
    pub fn withdraw(ctx: Context<Withdraw>) -> Result<()> {
        let sale_state = &ctx.accounts.sale_state;
        let amount = ctx.accounts.vault.amount;

        require!(amount > 0, SaleError::InvalidAmount);

        let seeds = &[
            b"sale_state".as_ref(),
            &[sale_state.bump],
        ];
        let signer = &[&seeds[..]];

        let transfer_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.admin_token_account.to_account_info(),
                authority: ctx.accounts.sale_state.to_account_info(),
            },
            signer,
        );
        token::transfer(transfer_ctx, amount)?;

        msg!("Withdrawn: {} tokens", amount);
        Ok(())
    }

    /// 5. 토큰 구매 (Participate)
    pub fn buy(ctx: Context<Buy>, usdt_amount: u64) -> Result<()> {
        let sale_state = &mut ctx.accounts.sale_state;
        let user_info = &mut ctx.accounts.user_info;
        let clock = Clock::get()?;

        require!(!sale_state.is_paused, SaleError::SalePaused);
        require!(
            clock.unix_timestamp >= sale_state.start_time && clock.unix_timestamp <= sale_state.end_time,
            SaleError::SaleNotActive
        );
        require!(usdt_amount > 0, SaleError::InvalidAmount);

        let token_amount = usdt_amount
            .checked_mul(sale_state.rate)
            .ok_or(SaleError::Overflow)?;

        let transfer_ctx = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_usdt_ata.to_account_info(),
                to: ctx.accounts.usdt_vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        );
        token::transfer(transfer_ctx, usdt_amount)?;

        user_info.buyer = ctx.accounts.user.key();
        user_info.deposit_amount = user_info.deposit_amount
            .checked_add(usdt_amount)
            .ok_or(SaleError::Overflow)?;
        user_info.token_allocation = user_info.token_allocation
            .checked_add(token_amount)
            .ok_or(SaleError::Overflow)?;
        user_info.has_claimed = false;

        sale_state.total_sold_usdt = sale_state.total_sold_usdt
            .checked_add(usdt_amount)
            .ok_or(SaleError::Overflow)?;

        msg!("Buy Success: User={}, USDT={}, Allocation={}", ctx.accounts.user.key(), usdt_amount, token_amount);
        Ok(())
    }

    /// 6. 토큰 클레임 (Claim)
    pub fn claim(ctx: Context<Claim>) -> Result<()> {
        let sale_state = &ctx.accounts.sale_state;
        let user_info = &mut ctx.accounts.user_info;
        let clock = Clock::get()?;

        require!(
            clock.unix_timestamp >= sale_state.lockup_end_time,
            SaleError::LockupNotEnded
        );
        require!(!user_info.has_claimed, SaleError::AlreadyClaimed);
        require!(user_info.token_allocation > 0, SaleError::NoAllocation);

        let amount = user_info.token_allocation;
        
        let seeds = &[
            b"sale_state".as_ref(),
            &[sale_state.bump],
        ];
        let signer = &[&seeds[..]];

        let transfer_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.sale_token_vault.to_account_info(),
                to: ctx.accounts.user_token_ata.to_account_info(),
                authority: ctx.accounts.sale_state.to_account_info(),
            },
            signer,
        );
        token::transfer(transfer_ctx, amount)?;

        user_info.has_claimed = true;

        msg!("Claim Success: User={}, Amount={}", ctx.accounts.user.key(), amount);
        Ok(())
    }
}

// --- Data Structures & Contexts ---

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init, 
        payer = admin, 
        space = 8 + SaleState::INIT_SPACE,
        seeds = [b"sale_state"],
        bump
    )]
    pub sale_state: Account<'info, SaleState>,
    pub usdt_mint: Account<'info, Mint>,
    pub sale_token_mint: Account<'info, Mint>,
    #[account(
        init,
        payer = admin,
        associated_token::mint = usdt_mint,
        associated_token::authority = sale_state,
    )]
    pub usdt_vault: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = admin,
        associated_token::mint = sale_token_mint,
        associated_token::authority = sale_state,
    )]
    pub sale_token_vault: Account<'info, TokenAccount>,
    #[account(mut)]
    pub admin: Signer<'info>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct UpdateSaleParams<'info> {
    #[account(
        mut,
        seeds = [b"sale_state"],
        bump = sale_state.bump,
        has_one = admin
    )]
    pub sale_state: Account<'info, SaleState>,
    pub admin: Signer<'info>,
}

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    #[account(
        mut,
        seeds = [b"sale_state"],
        bump = sale_state.bump,
        has_one = admin
    )]
    pub sale_state: Account<'info, SaleState>,
    pub admin: Signer<'info>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(
        has_one = admin,
        seeds = [b"sale_state"],
        bump = sale_state.bump,
    )]
    pub sale_state: Account<'info, SaleState>,
    pub admin: Signer<'info>,
    
    // 출금할 대상 Vault (SaleState가 오너)
    #[account(
        mut,
        constraint = vault.owner == sale_state.key()
    )]
    pub vault: Account<'info, TokenAccount>,
    
    // 자금을 받을 관리자 지갑
    #[account(mut)]
    pub admin_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Buy<'info> {
    #[account(
        mut,
        seeds = [b"sale_state"],
        bump = sale_state.bump
    )]
    pub sale_state: Account<'info, SaleState>,
    #[account(
        init_if_needed,
        payer = user,
        space = 8 + UserInfo::INIT_SPACE,
        seeds = [b"user_info", user.key().as_ref()],
        bump
    )]
    pub user_info: Account<'info, UserInfo>,
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        constraint = user_usdt_ata.mint == sale_state.usdt_mint,
        constraint = user_usdt_ata.owner == user.key()
    )]
    pub user_usdt_ata: Account<'info, TokenAccount>,
    #[account(
        mut,
        address = sale_state.usdt_vault
    )]
    pub usdt_vault: Account<'info, TokenAccount>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Claim<'info> {
    #[account(
        seeds = [b"sale_state"],
        bump = sale_state.bump
    )]
    pub sale_state: Account<'info, SaleState>,
    #[account(
        mut,
        seeds = [b"user_info", user.key().as_ref()],
        bump,
        constraint = user_info.buyer == user.key()
    )]
    pub user_info: Account<'info, UserInfo>,
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        init_if_needed,
        payer = user,
        associated_token::mint = sale_token_mint,
        associated_token::authority = user,
    )]
    pub user_token_ata: Account<'info, TokenAccount>,
    #[account(address = sale_state.sale_token_mint)]
    pub sale_token_mint: Account<'info, Mint>,
    #[account(
        mut,
        address = sale_state.sale_token_vault
    )]
    pub sale_token_vault: Account<'info, TokenAccount>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

// --- State Structs ---

#[account]
pub struct SaleState {
    pub admin: Pubkey,
    pub usdt_mint: Pubkey,
    pub sale_token_mint: Pubkey,
    pub usdt_vault: Pubkey,
    pub sale_token_vault: Pubkey,
    pub start_time: i64,
    pub end_time: i64,
    pub lockup_end_time: i64,
    pub rate: u64,
    pub total_sold_usdt: u64,
    pub is_paused: bool,
    pub bump: u8,
}

impl SaleState {
    pub const INIT_SPACE: usize = 32*5 + 8*5 + 1 + 1;
}

#[account]
pub struct UserInfo {
    pub buyer: Pubkey,
    pub deposit_amount: u64,
    pub token_allocation: u64,
    pub has_claimed: bool,
}

impl UserInfo {
    pub const INIT_SPACE: usize = 32 + 8 + 8 + 1;
}

// --- Error Codes ---

#[error_code]
pub enum SaleError {
    #[msg("Invalid time range for sale.")]
    InvalidTimeRange,
    #[msg("Rate must be greater than zero.")]
    InvalidRate,
    #[msg("Sale is currently paused.")]
    SalePaused,
    #[msg("Sale is not currently active.")]
    SaleNotActive,
    #[msg("Invalid amount.")]
    InvalidAmount,
    #[msg("Calculation overflow.")]
    Overflow,
    #[msg("Lockup period has not ended yet.")]
    LockupNotEnded,
    #[msg("Tokens already claimed.")]
    AlreadyClaimed,
    #[msg("No token allocation found.")]
    NoAllocation,
}
