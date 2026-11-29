use super::*;

impl Game<'_> {
    /// Server-verified block change applied on the client (`BlockUpdate` / `SectionBlocksUpdate`).
    pub(in crate::game) fn native_client_block_update(
        &self,
        pos: BlockPos,
        old: BlockStateId,
        new: BlockStateId,
    ) {
        self.fire_client_block_update(pos, old, new);
    }
}
