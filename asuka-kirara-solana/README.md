# Asuka Kirara Private Sale Contract (Solana)

본 프로젝트는 아스카 키라라 IP 기반 토큰의 **프라이빗 세일(Private Sale)**을 위한 Solana 스마트 컨트랙트(Program)입니다.  
Solana의 **Anchor Framework**를 사용하여 개발되었습니다.

## 1. 프로젝트 개요

- **목적**: CEX 상장 전 초기 투자 유치 및 마케팅
- **결제 통화**: USDT (SPL Token)
- **지급 통화**: 프로젝트 토큰 (SPL Token)
- **핵심 메커니즘**:
  1. **구매 (Buy)**: 유저가 USDT를 지불하면 구매 금액(USD)이 온체인에 기록됩니다.
  2. **락업 (Lock-up)**: 구매한 토큰은 즉시 지급되지 않고 컨트랙트 볼트(Vault)에 보관됩니다.
  3. **클레임 (Claim)**: 지정된 락업 종료 시점 이후, 유저가 직접 수령합니다.

## 2. 기술 스택 (Tech Stack)

- **Blockchain**: Solana
- **Language**: Rust
- **Framework**: Anchor Framework
- **Token Standard**: SPL Token (Program Derived Address 사용)

## 3. 주요 기능 (Features)

### Admin (관리자)
- **Initialize**: 세일 상태 초기화 (시작/종료 시간, 토큰 가격, 락업 종료일 설정)
- **Pause/Resume**: 비상 시 세일 일시 중단 및 재개
- **Withdraw**: 세일 종료 후 모금된 USDT 및 잔여 판매 토큰 회수

### User (사용자)
- **Buy (Participate)**:
  - USDT(SPL)를 컨트랙트 계정으로 전송
  - 구매자의 지갑 주소와 구매 금액(USDT)을 온체인 State에 기록
- **Claim**:
  - 락업 기간이 지난 후 호출 가능
  - 기록된 구매 금액에 비례하여 계산된 토큰 수량 수령
  - 중복 수령 방지 (1회만 가능)

## 4. 데이터 구조 (State)

### Global State (Sale Info)
- `admin_pubkey`: 관리자 공개키
- `usdt_mint`: 결제 토큰(USDT) 주소
- `sale_token_mint`: 판매 토큰 주소
- `sale_start_time`: 세일 시작 시간
- `sale_end_time`: 세일 종료 시간
- `lockup_end_time`: 락업 해제 시간 (Claim 가능 시간)
- `total_sold_amount`: 총 판매된 USDT 금액

### User State (UserInfo)
- `buyer_pubkey`: 구매자 지갑 주소
- `deposit_amount`: 입금한 USDT 총액
- `token_allocation`: 수령 가능한 토큰 수량
- `has_claimed`: 클레임 여부 (Boolean)

## 5. 설치 및 실행 (Setup)

### 사전 요구 사항 (Prerequisites)
- [Rust](https://www.rust-lang.org/tools/install)
- [Solana Tool Suite](https://docs.solana.com/cli/install-solana-cli-tools)
- [Anchor](https://www.anchor-lang.com/docs/installation)
- [Yarn](https://yarnpkg.com/)

### 빌드 및 테스트
```bash
# 의존성 설치
yarn install

# 빌드
anchor build

# 테스트 실행 (Localnet)
anchor test
```

## 6. 개발 로드맵
1. 환경 설정 및 스캐폴딩 (Anchor Init)
2. State 구조체 정의 (Account)
3. 에러 코드 정의 (ErrorCode)
4. Instruction 구현 (Initialize, Buy, Claim)
5. 단위 테스트 작성 (TypeScript)
6. Devnet 배포 및 테스트
