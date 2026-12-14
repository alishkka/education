# Solana Level 1 Token Starter

Учебный starter для итоговых заданий первого уровня курса Superteam KZ. Он показывает современный минимальный каркас токен-программы без привязки к legacy JavaScript SDK.

> Это исходная точка, а не готовое решение. Не работайте напрямую в ветке `main`: для каждого задания создавайте отдельную ветку.

## Как получить проект через GitHub

Если вы ещё не работали с GitHub:

1. Нажмите **Fork** в правом верхнем углу страницы и создайте копию репозитория в своём аккаунте.
2. На странице своей копии нажмите **Code** и скопируйте HTTPS-ссылку.
3. Выполните в терминале:

   ```bash
   git clone <ссылка-на-ваш-fork>
   cd education
   git checkout -b task/01-tests
   ```

4. После выполнения задания сохраните изменения:

   ```bash
   git add .
   git commit -m "Complete task 01 tests"
   git push -u origin task/01-tests
   ```

5. Отправьте преподавателю ссылку на ветку `task/01-tests` или на последний commit.

Не знаете Git? Для этих заданий достаточно операций `clone`, `checkout -b`, `add`, `commit` и `push`; команды выше можно использовать как готовый сценарий.

## Задание 1 — покрыть токен-программу тестами

В проекте уже есть минимальный LiteSVM-тест `create_token`. Его нужно усилить и добавить тесты остальных реализованных инструкций.

### Что нужно сделать

- В тесте `create_token` проверить `decimals`, mint authority, supply и владельца mint, а не только наличие аккаунта.
- Покрыть `create_token_account`: проверить владельца token account, mint и token program.
- Покрыть `mint_tokens`: проверить изменение баланса получателя и общего supply.
- Покрыть `transfer_tokens`: проверить оба баланса и неизменность общего supply.
- Добавить негативные сценарии: нулевая сумма, неверный authority, другой mint и одинаковые source/destination.
- Обновить README в своём fork: указать версии, команды запуска и кратко описать добавленные тесты.

### Готовность задания

Чистый checkout вашей ветки должен проходить:

```bash
anchor build --ignore-keys
cargo test --workspace --locked
```

Флаг `--ignore-keys` нужен только потому, что локальный program keypair намеренно не хранится в учебном репозитории. Для собственного devnet-деплоя создайте keypair локально и синхронизируйте ID командой `anchor keys sync`, но не добавляйте файл keypair в Git.

Не публикуйте keypair, seed phrase, приватные ключи или `.env` с секретами.

Следующие задания выполняются в ветках `task/02-burn` и `task/03-escrow`. Их условия выдаются на учебной платформе; готовой реализации в starter нет.

## Зафиксированный стек

- Anchor CLI и crates: `1.1.2`
- Solana CLI: `3.1.10`
- Rust: `1.89.0`
- тесты программ: Rust + LiteSVM `0.10.0`
- токены: `anchor_spl::token_interface`, совместимый с Token Program и Token-2022
- рекомендуемый клиент для нового TypeScript-кода: `@solana/kit`

`@solana/web3.js` относится к legacy-стеку. TypeScript-клиент Anchor `@anchor-lang/core` по-прежнему зависит от `@solana/web3.js` v1, поэтому в этом starter тесты написаны на Rust и LiteSVM. Для нового клиентского приложения используйте `@solana/kit`, если задание явно не требует другого.

Оригинальный Token Program остается рабочим и широко используется. Для новых токенов в учебных заданиях используйте Token-2022, а program-код пишите через `token_interface`, чтобы сохранить совместимость с обоими Token Program.

## Что уже реализовано

- создание mint с выбранной token-программой;
- создание associated token account;
- выпуск токенов через `mint_to`;
- перевод через `transfer_checked`;
- проверки положительной суммы, полномочий, mint и token program на уровне Anchor accounts constraints;
- один эталонный LiteSVM-тест создания Token-2022 mint.

Функции `burn_tokens` и Escrow намеренно отсутствуют: студент реализует их в следующих заданиях.

## Быстрый старт

1. Установите версии из раздела «Зафиксированный стек» через AVM, rustup и официальный Solana installer.
2. Для локального прохождения заданий выполните `anchor build --ignore-keys`. Для собственного devnet-деплоя создайте локальный program keypair и выполните `anchor keys sync`. Не коммитьте keypair или seed phrase.
3. После первой сборки выполните `cargo test --workspace --locked`.
4. Разрабатывайте каждое задание в отдельной ветке: `task/01-tests`, `task/02-burn`, `task/03-escrow`.

Тест загружает собранный файл `target/deploy/solana_level_1_token_starter.so`, поэтому перед первым `cargo test` нужен `anchor build --ignore-keys`.

## Правила сдачи

- сдавайте публичную ссылку на GitHub-репозиторий и указывайте ветку или commit SHA;
- добавьте в README команды сборки и тестирования, ожидаемый результат и краткое описание архитектуры;
- не добавляйте в репозиторий private keys, seed phrases, `.env` с секретами или файлы keypair;
- не используйте `@solana/web3.js` в новом клиентском коде;
- для переводов токенов используйте `transfer_checked`, а не unchecked transfer;
- не подменяйте проверки полномочий только клиентской логикой: все критичные инварианты должны проверяться программой.

## Что считается современным решением

Современность здесь определяется не только номером версии. Решение должно использовать строгие account constraints, проверяемые state transitions, Token-2022 для нового токена, `token_interface` для совместимости, `transfer_checked` для переводов и воспроизводимые LiteSVM-тесты. Если официальные стабильные рекомендации Solana или Anchor изменятся, студент должен зафиксировать выбранные версии и объяснить отклонение в README.

## Задание 3: Escrow

Программа `programs/escrow` держит токены отправителя (`sender`) в отдельном vault, пока отправитель не отдаст их получателю (`receiver`) или не отменит сделку.

### Аккаунты

| Аккаунт | Адрес (PDA) | Что хранит |
|---|---|---|
| `DealCounter` | `["counter", sender]` | `next_deal_id`: следующий свободный номер сделки отправителя. Не закрывается никогда. |
| `EscrowState` | `["escrow", sender, deal_id (u64 LE)]` | `sender`, `receiver`, `mint`, `amount`, `deal_id`, `bump`, `status` |
| vault | `["vault", escrow_state]` | Token account (Token-2022 или Token), `authority = escrow_state`, `mint` сделки |

### Инструкции

| Инструкция | Кто подписывает | Что делает |
|---|---|---|
| `init_deal_counter` | sender | Один раз создаёт `DealCounter` с `next_deal_id = 0`. Повторный вызов падает: счётчик нельзя обнулить. |
| `initialize(deal_id, amount)` | sender | Требует `deal_id == next_deal_id`, `amount > 0`, `receiver != sender`. Создаёт `EscrowState` и пустой vault, увеличивает счётчик. |
| `deposit` | sender | Переводит `amount` в vault через `transfer_checked`. Проверяет, что vault получил ровно `amount`. |
| `release` | sender | Переводит весь баланс vault на ATA получателя, закрывает vault и `EscrowState`, rent возвращается sender. |
| `cancel` | sender | Возвращает весь баланс vault отправителю, закрывает vault и `EscrowState`, rent возвращается sender. |

### State machine

```text
                 initialize                 deposit
  (нет сделки) ─────────────▶ Created ─────────────▶ Funded
                                 │                     │   │
                          cancel │              cancel │   │ release
                                 ▼                     ▼   ▼
                            Cancelled ◀────────────────┘  Released
                     (аккаунты закрыты)            (аккаунты закрыты)
```

| Из | Инструкция | В | Условие |
|---|---|---|---|
| — | `initialize` | `Created` | `deal_id == next_deal_id` |
| `Created` | `deposit` | `Funded` | vault получил ровно `amount` |
| `Created`, `Funded` | `cancel` | `Cancelled` | подписал sender |
| `Funded` | `release` | `Released` | подписал sender, ATA получателя |

Любой другой переход отклоняется (`InvalidStateTransition`). `Released` и `Cancelled` терминальные: `EscrowState` и vault закрываются в той же транзакции, поэтому повторный `release` или `cancel` получает `AccountNotInitialized`. Номер сделки после закрытия не освобождается: `DealCounter` уже ушёл вперёд, и `initialize` со старым `deal_id` получает `InvalidDealId`.

### Threat model

Доверие: sender контролирует сделку целиком. Получатель не подписывает ничего и до `release` ничем не защищён, sender может отменить сделку в любой момент до release. Это escrow «отправитель решает», а не арбитраж между сторонами: таймлока и третьего арбитра нет.

| Угроза | Защита | Тест |
|---|---|---|
| Чужой подписант вызывает `release` или `cancel` | `has_one = sender` + `Signer` | `fails_to_release_by_non_sender`, `fails_to_cancel_by_non_sender` |
| Подмена mint при `deposit`/`release` | `has_one = mint`, `token::mint` на всех token-аккаунтах | `fails_to_deposit_with_substituted_mint`, `fails_to_release_with_substituted_mint` |
| Подмена получателя | `has_one = receiver` | `fails_to_release_to_substituted_receiver` |
| Вывод на чужой token account | `associated_token::authority = receiver` | `fails_to_release_into_token_account_of_someone_else` |
| Вывод на не-ATA аккаунт получателя (другой адрес того же владельца) | `associated_token::*`: принимается только канонический ATA | `fails_to_release_into_non_ata_account_of_receiver` |
| Повторный `release`/`cancel`, двойной вывод | статус в каждой инструкции, закрытие аккаунтов | `fails_to_release_twice`, `fails_to_cancel_twice`, `fails_to_cancel_after_release` |
| Повторный `deposit` | `status == Created` | `fails_to_deposit_twice` |
| Release до депозита | `status == Funded` | `fails_to_release_before_deposit` |
| Повтор `deal_id` после закрытия сделки | монотонный `DealCounter`, который не закрывается | `fails_to_reopen_deal_id_after_release`, `..._after_cancel`, `fails_to_skip_ahead_in_deal_ids`, `fails_to_reset_deal_counter` |
| Нехватка баланса у sender | `transfer_checked` падает целиком, статус остаётся `Created` | `fails_to_deposit_with_insufficient_balance` |
| Посторонний переводит токены в vault, и `close_account` блокирует сделку навсегда | `release` и `cancel` выводят весь баланс vault, а не только `amount` | `tokens_sent_into_vault_by_third_party_do_not_lock_release`, `..._cancel` |
| Mint с Token-2022 transfer fee: в vault приходит меньше `amount` | `deposit` сверяет прирост баланса vault с `amount` (`UnexpectedDepositAmount`) | нет (стартер создаёт mint без расширений) |
| Общий vault для разных сделок | vault — PDA от адреса конкретной `EscrowState` | — |
| Нулевая сумма, sender = receiver | `require!` в `initialize` | `fails_on_zero_amount`, `fails_when_receiver_is_sender` |

Известные ограничения (вне модели, проверьте до mainnet):

- Расширения Token-2022 у mint не проверяются. Permanent delegate может вывести токены из vault, freeze authority может заморозить vault, transfer hook требует дополнительных аккаунтов, и `deposit` упадёт. Для реальных денег нужен allowlist расширений.
- ATA получателя должен существовать до `release`; программа его не создаёт.
- Каждая отрицательная проверка сверяет точный код ошибки и сравнивает lamports, owner и данные всех аккаунтов сделки до и после вызова.

### Сборка и тесты

```bash
anchor build --ignore-keys
cargo test --workspace --locked
```

`anchor build` собирает обе программы в `target/deploy/`; `escrow_tests.rs` загружает `escrow.so` и `solana_level_1_token_starter.so` (стартер нужен для создания mint, ATA и выпуска токенов).
