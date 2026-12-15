# SDK self-use acceptance

This update ports the reviewed SDK knowledge and agent handoff onto the public
ClickStack 2.0 source at `d036fc95525fcd6e0a0e9637fd015d504b791587`.
It adds a native-backed, read-only catalogue with six SDK components and twelve
accepted decisions, each tied to exact reviewed source bytes. The handoff
command loads the current SDK task and these decisions in one fresh process.

The original isolated implementation was independently SOURCE and CODE accepted
at `6840561915356d0bc34bee3b547decf45b00ea0d` and
`77a710971dab14af0858d76f466bfd019901350a`. The handoff successor at
`4a22c330eab7f3db1a84fb31ca08f405f55bd3b4` received independent CODE
and metadata ACCEPT with no P0/P1/P2 findings. This public port must still pass
its own source-build and GitHub CI before any release claim.

The catalogue project root identifies its data, not Rust correctness. Output
always has `authority=SDK_KNOWLEDGE_DATA_ONLY`, `native_code_verified=false`
and `release_authorized=false`. No Rust/runtime, existing authoring CLI, game
source or application tool pin is changed. The command does not inject itself
into arbitrary Codex chats or prove token savings. Agents must receive its
output through the task assignment workflow.

## Public-port checks

The source evidence files on public 2.0 were compared byte-for-byte with the
reviewed implementation before porting. Fresh `npm ci --ignore-scripts` and
`npm run setup` passed from this public-source checkout. The source-built Native
and Wasm digests matched the established version 2 toolchain. The focused
self-use suite passed 10/10; the full `npm test` passed 65/65. An independent
reviewer accepted the exact public-port diff with P0/P1/P2=0/0/0. Remote GitHub
CI and any later release remain separate evidence.
