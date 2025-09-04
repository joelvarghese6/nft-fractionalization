use anchor_lang::prelude::*;
use anchor_spl::token_interface::{TokenAccount, Mint};
use mpl_bubblegum::state::TreeConfig;
use solana_program::pubkey::Pubkey;
use spl_account_compression::{program::SplAccountCompression, Noop};

declare_id!("A7ZojpTKqPXSTVadQNKshvR919Wc6o59ZMvBEPbksUYf");

#[derive(Clone)]
pub struct MplBubblegum;

impl anchor_lang::Id for MplBubblegum {
    fn id() -> Pubkey {
        mpl_bubblegum::id()
    }
}

const TRANSFER_DISCRIMINATOR: &[u8; 8] = &[163, 52, 200, 231, 140, 3, 69, 186];

#[program]
pub mod nft_fract {
    use anchor_lang::solana_program;

    use super::*;

    pub fn claim_nft(
        ctx: Context<ReclaimNft>,
        root: [u8; 32],
        data_hash: [u8; 32],
        creator_hash: [u8; 32],
        nonce: u64,
        index: u32,
    ) -> Result<()> {
        //check for balance

        let balance = ctx.accounts.token_account.amount;
        let total_supply = ctx.accounts.mint.supply;
        require!(
            balance * 100 > total_supply * 80,
            CustomError::NotEnoughForReclaim
        );

        //Burn Tokens

        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_accounts = Burn {
            mint: ctx.accounts.mint.to_account_info(),
            from: ctx.accounts.token_account.to_account_info(),
            authority: ctx.accounts.payer.to_account_info(),
        };

        let bump = &[ctx.bumps.mint];
        let signer_seeds: &[&[&[u8]]] = &[&[b"mint", bump]];

        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);
        burn(cpi_ctx, amount)?;


        // NFT claiming process
        let mut accounts: Vec<solana_program::instruction::AccountMeta> = vec![
            AccountMeta::new_readonly(ctx.accounts.tree_authority.key(), false),
            AccountMeta::new_readonly(ctx.accounts.nft_owner.key(), true),
            AccountMeta::new_readonly(ctx.accounts.nft_owner.key(), false),
            AccountMeta::new_readonly(ctx.accounts.new_owner.key(), false),
            AccountMeta::new(ctx.accounts.merkle_tree.key(), false),
            AccountMeta::new_readonly(ctx.accounts.log_wrapper.key(), false),
            AccountMeta::new_readonly(ctx.accounts.compression_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
        ];

        let data: Vec<u8> = [
            TRANSFER_DISCRIMINATOR.as_ref(),
            root.as_ref(),
            data_hash.as_ref(),
            creator_hash.as_ref(),
            &nonce.to_le_bytes(),
            &index.to_le_bytes(),
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect();

        let mut account_infos: Vec<AccountInfo> = vec![
            ctx.accounts.tree_authority.to_account_info(),
            ctx.accounts.nft_owner.to_account_info(),
            ctx.accounts.nft_owner.to_account_info(),
            ctx.accounts.new_owner.to_account_info(),
            ctx.accounts.merkle_tree.to_account_info(),
            ctx.accounts.log_wrapper.to_account_info(),
            ctx.accounts.compression_program.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
        ];

        for acc in ctx.remaining_accounts.iter() {
            accounts.push(AccountMeta::new_readonly(acc.key(), false));
            account_infos.push(acc.to_account_info());
        }

        solana_program::program::invoke_signed(
            &solana_program::instruction::Instruction {
                program_id: ctx.accounts.bubblegum_program.key(),
                accounts,
                data,
            },
            &account_infos[..],
            &[&[b"nft-owner-seed", &[*ctx.bumps.get("leaf_owner").unwrap()]]],
        )
        .map_err(Into::into)
    }
}

#[derive(Accounts)]
pub struct ReclaimNft<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        mut,
        seeds = [b"mint"],
        bump,
        mint::authority = mint,
    )]
    pub mint: Account<'info, Mint>,

    #[account(mut)]
    pub token_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,

    #[account(
        seeds = [merkle_tree.key().as_ref()],
        bump,
        seeds::program = bubblegum_program.key()
    )]
    pub tree_authority: Account<'info, TreeConfig>,

    #[account(
        seeds = [b"nft-owner-seed"],
        bump
    )]
    pub nft_owner: UncheckedAccount<'info>,

    pub new_owner: UncheckedAccount<'info>,

    #[account(mut)]
    pub merkle_tree: UncheckedAccount<'info>,
    pub log_wrapper: Program<'info, Noop>, // This creates log to track cNFTs
    pub compression_program: Program<'info, SplAccountCompression>,
    pub bubblegum_program: Program<'info, MplBubblegum>,
    pub system_program: Program<'info, System>,
}

#[error_code]
pub enum CustomError {
    #[msg("User does not hold more than 80% of total supply.")]
    NotEnoughForReclaim,
}
