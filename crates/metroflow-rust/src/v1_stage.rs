//! Persistent exact access rows. Immutable blocks keep rollback clones cheap;
//! cached readiness skips only blocks whose every original predicate is false.
#[cfg(feature="python-extension")]
use pyo3::prelude::*;
use crate::core_error::{CoreError,CoreResult};
use std::sync::Arc;

pub(crate) type Access = (usize, f64, f64, f64);
const BLOCK_ROWS: usize = 256;
const ALLOCATION_PADDING: usize = 128;

// Exact in-memory codec only. Copy integer bits by value; never borrow an
// unaligned packed field. The existing logical/checkpoint Access is unchanged.
#[repr(C,packed)]
#[derive(Clone,Copy)]
pub(crate) struct PackedAccess { leg:u32, mass:u64, birth:u64, delay:u64 }
impl PackedAccess {
    fn encode(a:Access)->Option<Self>{
        Some(Self{leg:u32::try_from(a.0).ok()?,mass:a.1.to_bits(),birth:a.2.to_bits(),delay:a.3.to_bits()})
    }
    fn decode(self)->Access{
        (self.leg as usize,f64::from_bits(self.mass),f64::from_bits(self.birth),f64::from_bits(self.delay))
    }
}
const _:()=assert!(std::mem::size_of::<PackedAccess>()==28);
pub(crate) fn packed_stage_enabled()->bool{
    cfg!(all(feature="native-cli",not(feature="python-extension"))) &&
        std::env::var_os("METROFLOW_NATIVE_PACKED_STAGE").as_deref()==Some(std::ffi::OsStr::new("1"))
}
// Sealed full blocks only. Each row holds 4+8+1+1 bytes; the two
// sorted dictionaries follow the row array in the same byte allocation.
#[derive(Clone)]
pub(crate) struct SealedAccess {
    data: Vec<u8>,
    births: usize,
}
impl SealedAccess {
    const STRIDE:usize=14;
    const EXTRA:usize=std::mem::size_of::<Self>()+ALLOCATION_PADDING;
    fn bytes(&self)->usize {self.data.capacity()+Self::EXTRA}
    fn get(&self,i:usize)->Access {
        assert!(i<BLOCK_ROWS);
        let a=i*Self::STRIDE;
        let leg=u32::from_le_bytes(self.data[a..a+4].try_into().unwrap()) as usize;
        let m=u64::from_le_bytes(self.data[a+4..a+12].try_into().unwrap());
        let base=BLOCK_ROWS*Self::STRIDE;
        let b=base+8*self.data[a+12] as usize;
        let d=base+8*(self.births+self.data[a+13] as usize);
        (leg,f64::from_bits(m),f64::from_bits(u64::from_le_bytes(self.data[b..b+8].try_into().unwrap())),
         f64::from_bits(u64::from_le_bytes(self.data[d..d+8].try_into().unwrap())))
    }
    fn unique(a:&mut [u64;BLOCK_ROWS])->usize{
        a.sort_unstable();
        let mut n=1;
        for i in 1..a.len(){if a[i]!=a[n-1]{a[n]=a[i];n+=1}}
        n
    }
    fn try_seal(rows:&Vec<PackedAccess>)->Option<Box<Self>>{
        if rows.len()!=BLOCK_ROWS{return None}
        let mut births=[0u64;BLOCK_ROWS];let mut delays=[0u64;BLOCK_ROWS];
        for (i,r) in rows.iter().enumerate(){births[i]=r.birth;delays[i]=r.delay;}
        let nb=Self::unique(&mut births);let nd=Self::unique(&mut delays);
        let len=Self::STRIDE*BLOCK_ROWS+8*(nb+nd);
        let raw=rows.capacity()*std::mem::size_of::<PackedAccess>();
        if len+Self::EXTRA>=raw{return None}
        let mut data=Vec::new();data.try_reserve_exact(len).ok()?;
        if data.capacity()+Self::EXTRA>=raw{return None}
        for r in rows {
            let l=r.leg;let m=r.mass;let b=r.birth;let d=r.delay;
            data.extend_from_slice(&l.to_le_bytes());data.extend_from_slice(&m.to_le_bytes());
            data.push(u8::try_from(births[..nb].binary_search(&b).ok()?).ok()?);
            data.push(u8::try_from(delays[..nd].binary_search(&d).ok()?).ok()?);
        }
        for &x in births[..nb].iter().chain(delays[..nd].iter()){data.extend_from_slice(&x.to_le_bytes())}
        assert_eq!(data.len(),len);
        Some(Box::new(Self{data,births:nb}))
    }
}
fn sealed_stage_enabled()->bool{
    packed_stage_enabled() && std::env::var_os("METROFLOW_NATIVE_STAGE_DICTIONARY").as_deref()==Some(std::ffi::OsStr::new("1"))
}
pub(crate) enum Rows { Wide(Vec<Access>), Packed(Vec<PackedAccess>), Sealed(Box<SealedAccess>) }
impl Clone for Rows {
    fn clone(&self)->Self{
        match self{
            Self::Wide(v)=>{let mut x=Vec::with_capacity(v.capacity());x.extend_from_slice(v);Self::Wide(x)}
            Self::Packed(v)=>{let mut x=Vec::with_capacity(v.capacity());x.extend_from_slice(v);Self::Packed(x)}
            Self::Sealed(v)=>Self::Sealed(v.clone())
        }
    }
}
#[derive(Clone)]
pub(crate) enum RowIter<'a>{Wide(std::slice::Iter<'a,Access>),Packed(std::slice::Iter<'a,PackedAccess>),Sealed(&'a SealedAccess,usize)}
impl Iterator for RowIter<'_>{
    type Item=Access;
    fn next(&mut self)->Option<Access>{match self{Self::Wide(v)=>v.next().copied(),Self::Packed(v)=>v.next().copied().map(PackedAccess::decode),Self::Sealed(v,i)=>{if *i>=BLOCK_ROWS{None}else{let r=v.get(*i);*i+=1;Some(r)}}}}
}
impl Rows{
    fn with_capacity(n:usize,packed:bool)->Self{
        if packed{Self::Packed(Vec::with_capacity(n))}else{Self::Wide(Vec::with_capacity(n))}
    }
    fn try_with_capacity(n:usize,packed:bool)->Result<Self,std::collections::TryReserveError>{
        if packed{let mut v=Vec::new();v.try_reserve_exact(n)?;Ok(Self::Packed(v))}
        else{let mut v=Vec::new();v.try_reserve_exact(n)?;Ok(Self::Wide(v))}
    }
    fn packed(&self)->bool{!matches!(self,Self::Wide(_))}
    pub(crate) fn len(&self)->usize{match self{Self::Wide(v)=>v.len(),Self::Packed(v)=>v.len(),Self::Sealed(_)=>BLOCK_ROWS}}
    fn is_empty(&self)->bool{self.len()==0}
    fn capacity(&self)->usize{match self{Self::Wide(v)=>v.capacity(),Self::Packed(v)=>v.capacity(),Self::Sealed(_)=>BLOCK_ROWS}}
    fn payload_bytes(&self)->usize{match self{Self::Sealed(v)=>v.bytes(),Self::Packed(v)=>28*v.capacity(),Self::Wide(v)=>std::mem::size_of::<Access>()*v.capacity()}}
    fn iter(&self)->RowIter<'_>{self.iter_from(0)}
    pub(crate) fn wide_iter(&self)->std::slice::Iter<'_,Access>{match self{Self::Wide(v)=>v.iter(),Self::Packed(_)|Self::Sealed(_)=>panic!("packed access is incompatible with borrowed research sorting")}}
    fn get(&self,i:usize)->Option<Access>{match self{Self::Wide(v)=>v.get(i).copied(),Self::Packed(v)=>v.get(i).copied().map(PackedAccess::decode),Self::Sealed(v)=>(i<BLOCK_ROWS).then(||v.get(i))}}
    fn last(&self)->Option<Access>{self.len().checked_sub(1).and_then(|i|self.get(i))}
    fn iter_from(&self,skip:usize)->RowIter<'_>{match self{Self::Wide(v)=>RowIter::Wide(v[skip..].iter()),Self::Packed(v)=>RowIter::Packed(v[skip..].iter()),Self::Sealed(v)=>{assert!(skip<=BLOCK_ROWS);RowIter::Sealed(v,skip)}}}
    fn count_due(&self,deadline:f64,avx:bool)->usize{
        #[cfg(target_arch="x86_64")]
        if avx {
            if std::is_x86_feature_detected!("avx"){
                // SAFETY: runtime AVX detection and bounded by-value loads.
                match self {
                    Self::Packed(v)=>return unsafe{packed_due_avx(v,deadline)},
                    Self::Sealed(v)=>return unsafe{sealed_due_avx(v,deadline)},
                    Self::Wide(_)=>{}
                }
            }
        }
        self.iter().filter(|a|a.2+a.3<=deadline).count()
    }
    fn seal(&mut self){
        if let Self::Packed(v)=self{
            if let Some(d)=SealedAccess::try_seal(v){*self=Self::Sealed(d);}
        }
    }
    fn push(&mut self,row:Access){
        match self{
            Self::Sealed(_)=>unreachable!("sealed full block cannot be appended"),
            Self::Wide(v)=>v.push(row),
            Self::Packed(v)=>{
                if let Some(a)=PackedAccess::encode(row){v.push(a);return;}
                // Wide fallback preserves the full index. The existing
                // append envelope charges a full wide tail in addition to
                // the retained old blocks; do not take a packing credit.
                let mut w=Vec::with_capacity(v.capacity().max(v.len()+1));
                w.extend(v.iter().copied().map(PackedAccess::decode));
                w.push(row);*self=Self::Wide(w);
            }
        }
    }
}


fn stage_avx_requested()->bool{
    std::env::var_os("METROFLOW_NATIVE_PACKED_STAGE_AVX").as_deref()==Some(std::ffi::OsStr::new("1"))
}
#[cfg(target_arch="x86_64")]
#[target_feature(enable="avx")]
unsafe fn packed_due_avx(rows:&[PackedAccess],deadline:f64)->usize{
    use std::arch::x86_64::*;
    let mut n=0;
    let mut chunks=rows.chunks_exact(4);
    let limit=_mm256_set1_pd(deadline);
    for q in &mut chunks{
        let [a,b,c,d]=[q[0].decode(),q[1].decode(),q[2].decode(),q[3].decode()];
        let births=_mm256_setr_pd(a.2,b.2,c.2,d.2);
        let delays=_mm256_setr_pd(a.3,b.3,c.3,d.3);
        let ready=_mm256_add_pd(births,delays);
        let cmp=_mm256_cmp_pd::<{_CMP_LE_OQ}>(ready,limit);
        n+=(_mm256_movemask_pd(cmp) as u32).count_ones() as usize;
    }
    n+chunks.remainder().iter().filter(|p|{let a=p.decode();a.2+a.3<=deadline}).count()
}

#[cfg(target_arch="x86_64")]
#[target_feature(enable="avx")]
unsafe fn sealed_due_avx(rows:&SealedAccess,deadline:f64)->usize{
    use std::arch::x86_64::*;
    let mut n=0;
    let limit=_mm256_set1_pd(deadline);
    for i in (0..BLOCK_ROWS).step_by(4){
        let [a,b,c,d]=[rows.get(i),rows.get(i+1),rows.get(i+2),rows.get(i+3)];
        let r=_mm256_add_pd(_mm256_setr_pd(a.2,b.2,c.2,d.2),_mm256_setr_pd(a.3,b.3,c.3,d.3));
        n+=(_mm256_movemask_pd(_mm256_cmp_pd::<{_CMP_LE_OQ}>(r,limit))as u32).count_ones()as usize;
    }
    n
}

pub(crate) struct Block {
    pub(crate) rows: Rows,
    pub(crate) min_ready: f64,
    pub(crate) max_ready: f64,
    sorted_leg: bool,
    max_leg: usize,
    max_born: f64,
    valid: bool,
}
impl Clone for Block {
    fn clone(&self) -> Self {
        let rows = self.rows.clone();
        Self {
            rows,
            min_ready: self.min_ready,
            max_ready: self.max_ready,
            sorted_leg: self.sorted_leg,
            max_leg: self.max_leg,
            max_born: self.max_born,
            valid: self.valid,
        }
    }
}
impl Block {
    fn new(rows: Rows) -> Self {
        let mut min_ready = f64::INFINITY;
        let mut max_ready = f64::NEG_INFINITY;
        for a in rows.iter() {
            let ready = a.2 + a.3;
            min_ready = min_ready.min(ready);
            max_ready = max_ready.max(ready);
        }
        let max_leg = rows.iter().map(|a| a.0).max().unwrap_or(0);
        let max_born = rows.iter().map(|a| a.2).fold(0., f64::max);
        let valid = rows.iter().all(|a|valid(&a));
        let sorted_leg=rows.iter().zip(rows.iter().skip(1)).all(|(a,b)|a.0<=b.0);
        Self {
            rows,
            min_ready,
            max_ready,
            sorted_leg,
            max_leg,
            max_born,
            valid,
        }
    }
    fn storage_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + 2 * std::mem::size_of::<usize>()
            + self.rows.payload_bytes()
            + ALLOCATION_PADDING
    }
}

#[derive(Clone)]
pub(crate) struct StageQueue {
    blocks: Vec<Arc<Block>>,
    len: usize,
    payload_bytes: usize,
    capacity_rows: usize,
    packed:bool,
    sealed:bool,
}
impl Default for StageQueue {
    fn default()->Self{Self{blocks:Vec::new(),len:0,payload_bytes:0,capacity_rows:0,packed:packed_stage_enabled(),sealed:sealed_stage_enabled()}}
}
impl StageQueue {
    #[cfg(test)] pub(crate) fn new_packed()->Self {Self{packed:true,sealed:false,..Self::default()}}
    #[cfg(test)] pub(crate) fn new_sealed()->Self {Self{sealed:true,..Self::new_packed()}}
    pub(crate) fn new() -> Self {
        Self::default()
    }
    pub(crate) fn len(&self) -> usize {
        self.len
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub(crate) fn capacity(&self) -> usize {
        self.capacity_rows
    }
    #[cfg(feature="native-cli")]
    pub(crate) fn sealed_block_count(&self)->usize{self.blocks.iter().filter(|b|matches!(b.rows,Rows::Sealed(_))).count()}
    pub(crate) fn block_count(&self) -> usize {
        self.blocks.len()
    }
    pub(crate) fn storage_bytes(&self) -> usize {
        self.payload_bytes
            + self.blocks.capacity() * std::mem::size_of::<Arc<Block>>()
            + if self.blocks.capacity() != 0 {
                ALLOCATION_PADDING
            } else {
                0
            }
    }
    /// Fresh row-wise checkpoint decoding can have different registry/tail
    /// capacities than a filtered queue. Include the largest append preflight,
    /// not merely its final allocation, without scanning logical rows.
    pub(crate) fn decoded_storage_upper_bytes(&self) -> usize {
        if self.len == 0 {
            return 0;
        }
        let blocks = self.len.div_ceil(BLOCK_ROWS);
        let tail = self.len % BLOCK_ROWS;
        let full = self.len / BLOCK_ROWS;
        let row_capacity = full
            .saturating_mul(BLOCK_ROWS)
            .saturating_add(if tail == 0 {
                0
            } else {
                tail.max(4).next_power_of_two()
            });
        let header =
            std::mem::size_of::<Block>() + 2 * std::mem::size_of::<usize>() + ALLOCATION_PADDING;
        let full_block = header + BLOCK_ROWS * std::mem::size_of::<Access>();
        blocks
            .saturating_mul(header)
            .saturating_add(row_capacity.saturating_mul(std::mem::size_of::<Access>()))
            .saturating_add(2 * full_block)
            .saturating_add(
                blocks
                    .saturating_add(2)
                    .saturating_mul(2)
                    .max(4)
                    .saturating_mul(std::mem::size_of::<Arc<Block>>()),
            )
            .saturating_add(ALLOCATION_PADDING)
    }
    /// Upper bound after appending, including a possible full tail copy and
    /// geometric pointer-registry growth. Caller charges live snapshot copies.
    pub(crate) fn append_upper_bytes(&self, additional: usize) -> usize {
        if additional == 0 {
            return self.storage_bytes();
        }
        let blocks = additional.div_ceil(BLOCK_ROWS).saturating_add(1);
        let block_bytes = std::mem::size_of::<Block>()
            + 2 * std::mem::size_of::<usize>()
            + BLOCK_ROWS * std::mem::size_of::<Access>()
            + ALLOCATION_PADDING;
        self.payload_bytes
            .saturating_add(blocks.saturating_mul(block_bytes))
            .saturating_add(
                self.blocks
                    .capacity()
                    .max(self.blocks.len().saturating_add(blocks).saturating_mul(2))
                    .saturating_mul(std::mem::size_of::<Arc<Block>>()),
            )
            .saturating_add(ALLOCATION_PADDING)
    }
    pub(crate) fn push(&mut self, row: Access) { self.push_partitioned(row,false); }
    pub(crate) fn push_partitioned(&mut self,row:Access,new_partition:bool){
        if new_partition || self
            .blocks
            .last()
            .is_none_or(|b| b.rows.len() == BLOCK_ROWS)
        {
            self.blocks
                .push(Arc::new(Block::new(Rows::with_capacity(4,self.packed))));
            let block = self.blocks.last().unwrap();
            self.payload_bytes += block.storage_bytes();
            self.capacity_rows += block.rows.capacity();
        }
        let head = self.blocks.last_mut().unwrap();
        let old_bytes = head.storage_bytes();
        let old_capacity = head.rows.capacity();
        let block = Arc::make_mut(head);
        block.sorted_leg &= block.rows.last().is_none_or(|a|a.0<=row.0);
        block.rows.push(row);
        if self.sealed && block.rows.len()==BLOCK_ROWS{block.rows.seal();}
        let ready = row.2 + row.3;
        block.min_ready = block.min_ready.min(ready);
        block.max_ready = block.max_ready.max(ready);
        block.max_leg = block.max_leg.max(row.0);
        block.max_born = block.max_born.max(row.2);
        block.valid &= valid(&row);
        self.payload_bytes = self.payload_bytes - old_bytes + block.storage_bytes();
        self.capacity_rows = self.capacity_rows - old_capacity + block.rows.capacity();
        self.len += 1;
    }
    pub(crate) fn extend(&mut self, rows: impl IntoIterator<Item = Access>) {
        for row in rows {
            self.push(row);
        }
    }
    pub(crate) fn iter(&self) -> impl Iterator<Item = Access> + '_ {
        self.blocks.iter().flat_map(|b| b.rows.iter())
    }
    pub(crate) fn blocks(&self)->&[Arc<Block>]{&self.blocks}
    pub(crate) fn iter_from(&self,mut skip:usize)->impl Iterator<Item=Access> + '_{
        let mut idx=0;
        while idx<self.blocks.len()&&skip>=self.blocks[idx].rows.len(){skip-=self.blocks[idx].rows.len();idx+=1;}
        self.blocks[idx..].iter().enumerate().flat_map(move |(i,b)|b.rows.iter_from(if i==0{skip}else{0}))
    }
    pub(crate) fn wide_iter_from(&self,mut skip:usize)->impl Iterator<Item=&Access>{
        let mut idx=0;
        while idx<self.blocks.len()&&skip>=self.blocks[idx].rows.len(){skip-=self.blocks[idx].rows.len();idx+=1;}
        self.blocks[idx..].iter().enumerate().flat_map(move |(i,b)|b.rows.wide_iter().as_slice()[if i==0{skip}else{0}..].iter())
    }
    // Canonical partitions have homogeneous clock keys and nondecreasing
    // leg order. All non-tail blocks within one partition are full.
    pub(crate) fn canonical_clock_order(&self,key:impl Fn(f64)->Option<u32>)->bool{
        let mut prev:Option<(u32,usize,usize)>=None;
        for b in &self.blocks{
            if b.rows.is_empty()||!b.valid||!b.sorted_leg{return false}
            let Some(k)=key(b.min_ready)else{return false};
            if key(b.max_ready)!=Some(k){return false}
            let first=b.rows.get(0).unwrap().0;let last=b.rows.last().unwrap().0;
            if let Some((pk,pl,pn))=prev{
                if pk>k||pk==k&&(pl>first||pn!=BLOCK_ROWS){return false}
            }
            prev=Some((k,last,b.rows.len()));
        }
        true
    }
    pub(crate) fn partitioned_block_bound(rows:usize,partitions:usize)->usize{
        rows.div_ceil(BLOCK_ROWS).saturating_add(partitions).saturating_add(1)
    }
    pub(crate) fn partitioned_storage_bound(rows:usize,partitions:usize)->usize{
        let b=Self::partitioned_block_bound(rows,partitions);
        let per=std::mem::size_of::<Block>()+2*std::mem::size_of::<usize>()+BLOCK_ROWS*std::mem::size_of::<Access>()+ALLOCATION_PADDING;
        b.saturating_mul(per.saturating_add(std::mem::size_of::<Arc<Block>>())).saturating_add(2*ALLOCATION_PADDING)
    }
    pub(crate) fn with_partition_capacity(rows:usize,partitions:usize)->CoreResult<Self>{
        let cap=Self::partitioned_block_bound(rows,partitions);
        let mut blocks=Vec::new();
        blocks.try_reserve_exact(cap).map_err(|_|CoreError::resource("delay calendar block registry allocation"))?;
        if blocks.capacity()!=cap{return Err(CoreError::resource("delay calendar block registry capacity differs"))}
        Ok(Self{blocks,..Self::default()})
    }
    pub(crate) fn append_shared_blocks(&mut self,blocks:&[Arc<Block>]){
        for b in blocks{
            self.len+=b.rows.len();self.payload_bytes+=b.storage_bytes();self.capacity_rows+=b.rows.capacity();
            self.blocks.push(b.clone());
        }
    }
    pub(crate) fn to_vec(&self) -> Vec<Access> {
        self.iter().collect()
    }
    pub(crate) fn valid_at(&self, legs: usize, time: f64) -> bool {
        self.blocks
            .iter()
            .all(|b| b.valid && b.max_leg < legs && b.max_born <= time + 1e-8)
    }
    pub(crate) fn due_count(&self, deadline: f64) -> usize {
        self.due_count_mode(deadline, self.packed && stage_avx_requested())
    }
    fn due_count_mode(&self, deadline:f64, avx:bool)->usize{
        self.blocks
            .iter()
            .map(|b| {
                if b.min_ready > deadline {
                    0
                } else if b.max_ready <= deadline {
                    b.rows.len()
                } else {
                    b.rows.count_due(deadline,avx)
                }
            })
            .sum()
    }
    /// Invoke callbacks in original global insertion order. Rows are not
    /// sorted, aggregated, rounded, expired, or removed before their predicate.
    pub(crate) fn retire_due(&mut self,deadline:f64,finish:impl FnMut(&Access))->usize{
        self.retire_due_mode(deadline,false,finish)
    }
    pub(crate) fn retire_due_mode(&mut self, deadline: f64, preserve_partitions:bool, mut finish: impl FnMut(&Access)) -> usize {
        let old = std::mem::take(&mut self.blocks);
        let mut blocks = Vec::with_capacity(old.len());
        let mut retired = 0;
        let mut payload_bytes = 0;
        let mut capacity_rows = 0;
        for block in old {
            let keep = if block.min_ready > deadline {
                Some(block)
            } else if block.max_ready <= deadline {
                for row in block.rows.iter() {
                    finish(&row);
                }
                retired += block.rows.len();
                None
            } else {
                let mut remaining = Rows::with_capacity(block.rows.len(),block.rows.packed());
                for row in block.rows.iter() {
                    if row.2 + row.3 <= deadline {
                        finish(&row);
                        retired += 1;
                    } else {
                        remaining.push(row);
                    }
                }
                if remaining.is_empty() {
                    None
                } else {
                    Some(Arc::new(Block::new(remaining)))
                }
            };
            if let Some(block) = keep {
                payload_bytes += block.storage_bytes();
                capacity_rows += block.rows.capacity();
                blocks.push(block);
            }
        }
        self.len -= retired;
        self.blocks = blocks;
        self.payload_bytes = payload_bytes;
        self.capacity_rows = capacity_rows;
        self.compact_registry();
        // The original filtered blocks can retain most of a 256-row
        // allocation for only one live row. Stable, optional repacking changes
        // no logical row; it relieves a recurrent restore-vs-in-memory cost.
        if !preserve_partitions{self.repack_sparse_stable();}
        retired
    }
    /// Repartition only when actual fragmentation saves at least 256 KiB.
    /// Original immutable Arc blocks remain alive until replacement; this
    /// operation does not take credit for them during construction.
    fn repack_sparse_stable(&mut self) {
        if self.len == 0 || self.blocks.len() <= self.len.div_ceil(BLOCK_ROWS)+1 {
            return;
        }
        let count=self.len.div_ceil(BLOCK_ROWS);
        let full=self.len/BLOCK_ROWS;
        let tail=self.len%BLOCK_ROWS;
        let packed_slots=full.saturating_mul(BLOCK_ROWS)
            .saturating_add(if tail==0 {0}else{tail.max(4).next_power_of_two().min(BLOCK_ROWS)});
        let block_cost=std::mem::size_of::<Block>()
            + 2*std::mem::size_of::<usize>() + ALLOCATION_PADDING;
        let target=packed_slots.saturating_mul(std::mem::size_of::<Access>())
            .saturating_add(count.saturating_mul(block_cost))
            .saturating_add(count.saturating_mul(std::mem::size_of::<Arc<Block>>()));
        if self.storage_bytes().saturating_sub(target) < 256*1024 {
            return;
        }
        let mut new_blocks=Vec::new();
        if new_blocks.try_reserve_exact(count).is_err() {return;}
        // Allocate a new canonical sequence while the old remains immutable.
        // Each allocation is fallible; failed attempts leave self unchanged.
        let mut block=Rows::with_capacity(0,self.packed);
        let mut block_index=0usize;
        for row in self.iter() {
            if block.is_empty() {
                let final_tail=block_index==full && tail!=0;
                let capacity=if final_tail {tail.max(4).next_power_of_two().min(BLOCK_ROWS)}
                    else {BLOCK_ROWS};
                let Ok(next)=Rows::try_with_capacity(capacity,self.packed) else{return;};
                block=next;
            }
            block.push(row);
            if block.len()==BLOCK_ROWS
                || (block_index==full && tail!=0 && block.len()==tail) {
                if self.sealed && block.len()==BLOCK_ROWS{block.seal();}
                new_blocks.push(Arc::new(Block::new(std::mem::replace(&mut block,Rows::with_capacity(0,self.packed)))));
                block_index+=1;
            }
        }
        if !block.is_empty() || new_blocks.len()!=count {return;}
        let mut bytes=0usize;
        let mut cap=0usize;
        for b in &new_blocks {
            bytes=bytes.saturating_add(b.storage_bytes());
            cap=cap.saturating_add(b.rows.capacity());
        }
        // Exactly one logical replacement; old blocks are released here unless
        // an externally held immutable snapshot still owns their Arc backing.
        self.blocks=new_blocks;
        self.payload_bytes=bytes;
        self.capacity_rows=cap;
    }
    pub(crate) fn compact_registry(&mut self) {
        if self.blocks.is_empty() {
            self.blocks = Vec::new();
        } else if self.blocks.capacity() > 4096 && self.blocks.capacity() / 4 > self.blocks.len() {
            self.blocks.shrink_to_fit();
        }
    }
    fn shared_rows(&self, other: &Self) -> usize {
        // Inspection only; sort integer pointers instead of comparing O(B^2).
        let mut pointers: Vec<_> = other
            .blocks
            .iter()
            .map(|b| Arc::as_ptr(b) as usize)
            .collect();
        pointers.sort_unstable();
        self.blocks
            .iter()
            .filter(|b| pointers.binary_search(&(Arc::as_ptr(b) as usize)).is_ok())
            .map(|b| b.rows.len())
            .sum()
    }
}
impl From<Vec<Access>> for StageQueue {
    fn from(rows: Vec<Access>) -> Self {
        let mut q = Self::new();
        q.extend(rows);
        q
    }
}
pub(crate) struct StageIter<'a> {
    blocks: std::slice::Iter<'a, Arc<Block>>,
    rows: Option<RowIter<'a>>,
}
impl<'a> Iterator for StageIter<'a> {
    type Item = Access;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(row) = self.rows.as_mut().and_then(Iterator::next) {
                return Some(row);
            }
            self.rows = Some(self.blocks.next()?.rows.iter());
        }
    }
}
impl<'a> IntoIterator for &'a StageQueue {
    type Item = Access;
    type IntoIter = StageIter<'a>;
    fn into_iter(self) -> Self::IntoIter {
        StageIter {
            blocks: self.blocks.iter(),
            rows: None,
        }
    }
}

#[cfg_attr(feature="python-extension", pyclass)]
pub struct NativeStageQueue {
    queue: StageQueue,
}
fn valid(row: &Access) -> bool {
    row.1.is_finite()
        && row.1 > 0.
        && row.2.is_finite()
        && row.2 >= 0.
        && row.3.is_finite()
        && row.3 >= 0.
}
crate::optional_binding::optional_pymethods!(NativeStageQueue,
    [
    #[new]
    ] {
    fn new(rows: Vec<Access>) -> CoreResult<Self> {
        if !rows.iter().all(valid) {
            return Err(CoreError::value("invalid native stage row"));
        }
        Ok(Self { queue: rows.into() })
    }
    }
    [

    ] {

    fn fork(&self) -> Self {
        Self {
            queue: self.queue.clone(),
        }
    }
    }
    [

    ] {

    fn append(&mut self, row: Access) -> CoreResult<()> {
        if !valid(&row) {
            return Err(CoreError::value("invalid native stage row"));
        }
        self.queue.push(row);
        Ok(())
    }
    }
    [

    ] {

    fn snapshot(&self) -> Vec<Access> {
        self.queue.to_vec()
    }
    }
    [

    ] {

    fn retire_due(&mut self, deadline: f64) -> CoreResult<Vec<Access>> {
        if !deadline.is_finite() || deadline < 0. {
            return Err(CoreError::value("invalid native stage deadline"));
        }
        let mut rows = Vec::new();
        self.queue.retire_due(deadline, |a| rows.push(*a));
        Ok(rows)
    }
    }
    [

    ] {

    fn due_count(&self, deadline: f64) -> CoreResult<usize> {
        if !deadline.is_finite() || deadline < 0. {
            return Err(CoreError::value("invalid native stage deadline"));
        }
        Ok(self.queue.due_count(deadline))
    }
    }
    [

    ] {

    fn append_upper_bytes(&self, additional: usize) -> usize {
        self.queue.append_upper_bytes(additional)
    }
    }
    [

    ] {

    fn decoded_storage_upper_bytes(&self) -> usize {
        self.queue.decoded_storage_upper_bytes()
    }
    }
    [

    ] {

    fn storage_shape(&self) -> (usize, usize, usize, usize) {
        (
            self.queue.len(),
            self.queue.block_count(),
            self.queue.capacity(),
            self.queue.storage_bytes(),
        )
    }
    }
    [

    ] {

    fn shared_rows(&self, other: &Self) -> usize {
        self.queue.shared_rows(&other.queue)
    }
    }
);


#[cfg(test)]
mod stable_capacity_normal_form_tests {
    use super::*;
    #[test]
    fn sparse_survivors_repack_without_changing_order_or_f64_fields() {
        let mut q=StageQueue::new();
        let mut expected=Vec::new();
        for i in 0..(192*256usize) {
            let mass=f64::from_bits(0x3ff0000000000000u64+(i%29) as u64);
            let row=(i,mass,0.0,if i%256==0 {10.0} else {0.0});
            if i%256==0 {expected.push(row);}
            q.push(row);
        }
        assert_eq!(q.block_count(),192);
        let mut expired=0;
        let removed=q.retire_due(1.0, |_|expired+=1);
        assert_eq!(removed,192*255);
        assert_eq!(removed,expired);
        assert_eq!(q.len(),192);
        assert_eq!(q.iter().collect::<Vec<_>>(),expected);
        // Behavioral RED on the old filter: 192 huge sparse backings survive.
        assert!(q.block_count()<=q.len().div_ceil(256)+1,
            "must pack exact FIFO survivors into bounded source blocks");
        assert!(q.storage_bytes() < 192*64,
            "capacity-normalized source still retains dense filtered payload");
    }
}

#[cfg(test)]
mod delay_partition_block_tests{
    use super::*;
    #[test]
    fn immutable_clock_partitions_share_untouched_payload_and_survive_retire(){
        let key=|r:f64|Some((r/10.).ceil()as u32);
        let mut q=StageQueue::with_partition_capacity(520,3).unwrap();
        for i in 0..260{q.push_partitioned((i,1.,0.,10.),i==0);}
        for i in 0..260{q.push_partitioned((i,1.,0.,20.),i==0);}
        assert!(q.canonical_clock_order(key));assert_eq!(q.block_count(),4);
        assert_eq!(q.iter_from(259).count(),261);
        assert_eq!(q.iter_from(260).next().unwrap().0,0);
        let mut c=StageQueue::with_partition_capacity(520,3).unwrap();
        c.append_shared_blocks(q.blocks());
        assert_eq!(c.shared_rows(&q),520);
        let mut retired=0;c.retire_due_mode(10.,true,|_|retired+=1);
        assert_eq!(retired,260);assert_eq!(c.shared_rows(&q),260);
        assert!(c.canonical_clock_order(key));assert_eq!(q.len(),520);
        assert!(c.storage_bytes()<=StageQueue::partitioned_storage_bound(520,3));
        c.push((0,1.,0.,10.));assert!(!c.canonical_clock_order(key));
    }
}

#[cfg(test)]
mod exact_packed_access_tests {
    use super::*;
    fn bits(a:Access)->(usize,u64,u64,u64){(a.0,a.1.to_bits(),a.2.to_bits(),a.3.to_bits())}
    #[test]
    fn packed_bits_edge_values_and_wide_fallback_are_injective(){
        let values=[0,1,0x8000000000000000,0x0010000000000000,0x3ff0000000000000,0x7fefffffffffffff,0x7ff8000000000011];
        for leg in [0,1,u32::MAX as usize]{
            for &a in &values{for &b in &values{for &c in &values{
                let row=(leg,f64::from_bits(a),f64::from_bits(b),f64::from_bits(c));
                assert_eq!(bits(PackedAccess::encode(row).unwrap().decode()),bits(row));
            }}}
        }
        if usize::BITS>32{
            let mut q=StageQueue::new_packed();let mut w=StageQueue::new();
            let big=(u32::MAX as usize).checked_add(1).unwrap();
            for i in [0,1,big,2,3]{let row=(i,1.,0.,4.);let upper=q.append_upper_bytes(1);q.push(row);w.push(row);assert!(q.storage_bytes()<=upper);}
            assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),w.iter().map(bits).collect::<Vec<_>>());
            assert!(!q.blocks[0].rows.packed());
        }
    }
    #[test]
    fn packed_cow_sparse_retirement_and_repacking_keep_original_order(){
        let mut q=StageQueue::new_packed();let mut w=StageQueue::new();
        for i in 0..(192*256usize){
            let row=(i,0.125,0.,if i%256==0 {10.} else {0.});
            q.push(row);w.push(row);
        }
        let source=q.clone();let mut a=vec![];let mut b=vec![];
        assert_eq!(q.retire_due(1.,|r|a.push(bits(*r))),w.retire_due(1.,|r|b.push(bits(*r))));
        assert_eq!(a,b);assert_eq!(source.len(),192*256);
        assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),w.iter().map(bits).collect::<Vec<_>>());
        assert!(q.block_count()<=q.len().div_ceil(256)+1);
        assert!(q.storage_bytes()<192*64);
    }

    #[test]
    fn compact_live_access_storage_reduces_bytes_without_changing_wire_rows(){
        let mut wide=StageQueue::new();
        let mut packed=StageQueue::new_packed();
        for i in 0..(256*16){
            let row=(i%918450,f64::from_bits(0x3ff0000000000000+(i%31)as u64),if i%2==0{-0.0}else{10.},(i%17)as f64);
            wide.push(row);packed.push(row);
        }
        let bits=|q:&StageQueue|q.iter().map(|r|(r.0,r.1.to_bits(),r.2.to_bits(),r.3.to_bits())).collect::<Vec<_>>();
        assert_eq!(bits(&wide),bits(&packed));
        let mut w=wide.clone();let mut p=packed.clone();
        let mut x=Vec::new();let mut y=Vec::new();
        assert_eq!(w.retire_due(12.,|a|x.push(*a)),p.retire_due(12.,|a|y.push(*a)));
        assert_eq!(x.iter().map(|a|(a.0,a.1.to_bits(),a.2.to_bits(),a.3.to_bits())).collect::<Vec<_>>(),
                   y.iter().map(|a|(a.0,a.1.to_bits(),a.2.to_bits(),a.3.to_bits())).collect::<Vec<_>>());
        assert_eq!(bits(&w),bits(&p));assert_eq!(bits(&wide),bits(&packed));
        assert!(packed.storage_bytes()+4*4096<=wide.storage_bytes(),"packed resident payload must actually shrink by four bytes per slot");
    }
}

#[cfg(feature="native-cli")]
pub fn e8_stage_probe(mode:&str)->CoreResult<serde_json::Value>{
    use sha2::{Digest,Sha256};
    if !["wide","packed","avx","dict","dict-avx"].contains(&mode){return Err(CoreError::value("stage mode"))}
    let avx=mode=="avx"||mode=="dict-avx";
    let available=cfg!(target_arch="x86_64") && {
        #[cfg(target_arch="x86_64")] {std::is_x86_feature_detected!("avx")}
        #[cfg(not(target_arch="x86_64"))] {false}
    };
    if avx&&!available{return Err(CoreError::value("AVX unavailable"))}
    let mut q=StageQueue{packed:mode!="wide",sealed:mode.starts_with("dict"),..StageQueue::default()};
    let n=262144usize;
    for i in 0..n{
        q.push((i%918450, f64::from_bits(0x3ff0000000000000+(i%31) as u64),(i%127)as f64/4.,(i%61)as f64/8.));
    }
    let storage=q.storage_bytes();let cap=q.capacity();let blocks=q.block_count();
    let sealed_blocks=q.blocks.iter().filter(|b|matches!(b.rows,Rows::Sealed(_))).count();
    let mut checks=0usize;let mut lanes=0usize;let mut counts=Vec::new();
    for j in 0..32{
        let t=std::hint::black_box(5.+j as f64*0.75);
        let k=q.due_count_mode(t,avx);
        counts.push(k);checks+=1;
        if avx{lanes+=q.blocks.iter().filter(|b|b.min_ready<=t&&b.max_ready>t&&b.rows.packed()).map(|b|b.rows.len()/4*4).sum::<usize>();}
    }
    let mut hash=Sha256::new();
    let retired=q.retire_due(17.5,|a|{
        for x in [a.0 as u64,a.1.to_bits(),a.2.to_bits(),a.3.to_bits()]{hash.update(x.to_le_bytes());}
    });
    let digest=format!("{:x}",hash.finalize());
    let mut hash=Sha256::new();
    for a in q.iter(){for x in [a.0 as u64,a.1.to_bits(),a.2.to_bits(),a.3.to_bits()]{hash.update(x.to_le_bytes());}}
    let mut out=serde_json::json!({"mode":mode,"rows":n,"capacity_rows":cap,"blocks":blocks,"retained_bytes":storage,
      "query_count":checks,"due_counts":counts,"retired":retired,"surviving":q.len(),"retired_sha256":digest,
      "survivor_sha256":format!("{:x}",hash.finalize()),"avx_lanes":lanes,"scope":"actual StageQueue append, mixed readiness counts and stable retirement; no city performance claim"});
    if mode.starts_with("dict"){out["sealed_blocks"]=serde_json::json!(sealed_blocks);}
    Ok(out)
}
#[cfg(test)]
mod e8_avx_tests{
    use super::*;
    #[test]
    fn mixed_count_matches_scalar_at_binary64_boundaries(){
        let mut q=StageQueue::new_packed();
        for i in 0..4099{
            let b=if i%13==0{f64::MAX}else{(i%61) as f64*0.25};
            let d=if i%13==0{f64::MAX}else{(i%29) as f64*0.125};
            q.push((i,1.,b,d));
        }
        for j in 0..150{
            let t=j as f64/8.;
            for t in [t,t.next_down(),t.next_up()]{
                let expected=q.iter().filter(|a|a.2+a.3<=t).count();
                assert_eq!(q.due_count_mode(t,false),expected);
                assert_eq!(q.due_count_mode(t,true),expected);
            }
        }
    }
}

#[cfg(test)]
mod sealed_dictionary_tests{
    use super::*;
    fn bits(a:Access)->(usize,u64,u64,u64){(a.0,a.1.to_bits(),a.2.to_bits(),a.3.to_bits())}
    fn candidate()->StageQueue {StageQueue{sealed:true,..StageQueue::new_packed()}}
    #[test]fn full_cardinality_fallback_and_bit_codes(){
        let mut q=candidate();
        for i in 0..256{q.push((i,1.,f64::from_bits(i as u64),f64::from_bits(i as u64+1000)));}
        assert!(matches!(q.blocks[0].rows,Rows::Packed(_)));
        let mut p=candidate();let mut w=StageQueue::new_packed();
        let v=[0,1,0x8000000000000000,0x7ff8000000001234,0x7fefffffffffffff];
        for i in 0..256{let r=(i,1.,f64::from_bits(v[i%5]),f64::from_bits(v[(i+1)%5]));p.push(r);w.push(r);}
        assert!(matches!(p.blocks[0].rows,Rows::Sealed(_)));
        assert_eq!(p.iter().map(bits).collect::<Vec<_>>(),w.iter().map(bits).collect::<Vec<_>>());
        assert!(!p.valid_at(256,10.));
    }
    #[test]fn sealed_repack_and_avx_preserve_all_retirement_callbacks(){
        let mut q=candidate();let mut p=StageQueue::new_packed();
        for i in 0..(192*256+7){let r=(i,1.,0.,if i%16==0 {20.}else{0.});q.push(r);p.push(r);}
        for t in [0.,0.1,10.,20.]{assert_eq!(q.due_count_mode(t,true),p.due_count_mode(t,false));}
        let source=q.clone();let mut x=vec![];let mut y=vec![];
        assert_eq!(q.retire_due(1.,|r|x.push(bits(*r))),p.retire_due(1.,|r|y.push(bits(*r))));
        assert_eq!(x,y);assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),p.iter().map(bits).collect::<Vec<_>>());
        assert_eq!(source.len(),192*256+7);
        for i in 0..600{let r=(i,0.25,5.,10.);q.push(r);p.push(r);}
        assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),p.iter().map(bits).collect::<Vec<_>>());
    }

    #[test]
    fn sealed_full_blocks_preserve_order_and_reduce_real_payload(){
        let mut q=candidate();let mut p=StageQueue::new_packed();
        for i in 0..4097{
            let r=(i,f64::from_bits(0x3ff0000000000000+i as u64),if i%2==0{-0.}else{0.},(i%5)as f64);
            let upper=q.append_upper_bytes(1);
            q.push(r);p.push(r);
            assert!(q.storage_bytes()<=upper);
        }
        assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),p.iter().map(bits).collect::<Vec<_>>());
        assert!(q.storage_bytes()+4096*10<p.storage_bytes(),"sealed dictionary must reduce actual charged payload");
        let source=q.clone();let mut x=vec![];let mut y=vec![];
        assert_eq!(q.retire_due(2.,|r|x.push(bits(*r))),p.retire_due(2.,|r|y.push(bits(*r))));
        assert_eq!(x,y);
        assert_eq!(q.iter().map(bits).collect::<Vec<_>>(),p.iter().map(bits).collect::<Vec<_>>());
        assert_eq!(source.len(),4097);
    }
}
