//! Compartment tank: each cell holds one fluid, and a reservation binds the
//! cell. Held and reserved volumes are kept apart, so a litre is in one place.

/// Capacity of a tier 1 cell in millilitres.
pub const CELL_T1_ML: u64 = 100_000;

/// A reservation or withdrawal failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TankError {
    /// No cell has room for that fluid.
    NoRoom,
    /// The cell index does not exist or holds less than asked.
    Short,
    /// The compartment structure is absent or paused.
    Unavailable,
    /// The fluid is not registered in the factory.
    UnknownFluid,
    /// The requested cell does not exist.
    UnknownCell(usize),
    /// The requested cell is bound to a different fluid.
    WrongFluid(usize),
    /// The requested cell lacks room, including existing reservations.
    CellFull(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Cell<F> {
    fluid: Option<F>,
    designated: bool,
    held: u64,
    reserved: u64,
}

/// A tank of equal cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompartmentTank<F = String> {
    cells: Vec<Cell<F>>,
    capacity: u64,
}

impl CompartmentTank {
    /// `cells` tier 1 cells of 100,000 ml.
    pub fn tier1(cells: usize) -> Self {
        Self::with_capacity(cells, CELL_T1_ML)
    }

    /// `cells` cells of `capacity` ml each (higher tiers' figures are not given).
    pub fn with_capacity(cells: usize, capacity: u64) -> Self {
        Self::with_cells(cells, capacity)
    }

    /// Reserves space in the first compatible cell, preferring an already-bound cell.
    pub fn reserve(&mut self, fluid: &str, ml: u64) -> Result<usize, TankError> {
        self.reserve_kind(fluid.to_owned(), ml)
    }

    /// Fluid bound to a cell, if any.
    pub fn fluid(&self, cell: usize) -> Option<&str> {
        self.kind(cell).map(String::as_str)
    }
}

impl<F: Clone + Eq> CompartmentTank<F> {
    /// Creates equal cells for the caller's fluid identifier type.
    pub fn with_cells(cells: usize, capacity: u64) -> Self {
        Self {
            cells: vec![
                Cell {
                    fluid: None,
                    designated: false,
                    held: 0,
                    reserved: 0,
                };
                cells
            ],
            capacity,
        }
    }

    /// Selects a compatible bound cell first, then an unbound cell, in cell order.
    pub fn reserve_kind(&mut self, fluid: F, ml: u64) -> Result<usize, TankError> {
        let fits = |c: &Cell<F>| ml <= self.capacity - c.held - c.reserved;
        let cell = self
            .cells
            .iter()
            .position(|c| c.fluid.as_ref() == Some(&fluid) && fits(c))
            .or_else(|| self.cells.iter().position(|c| c.fluid.is_none() && fits(c)))
            .ok_or(TankError::NoRoom)?;
        self.reserve_at(cell, fluid, ml)?;
        Ok(cell)
    }

    /// Reserves the entire volume in exactly the selected cell or reports its index.
    pub fn reserve_at(&mut self, cell: usize, fluid: F, ml: u64) -> Result<(), TankError> {
        let c = self
            .cells
            .get_mut(cell)
            .ok_or(TankError::UnknownCell(cell))?;
        if c.fluid.as_ref().is_some_and(|f| f != &fluid) {
            return Err(TankError::WrongFluid(cell));
        }
        if ml > self.capacity - c.held - c.reserved {
            return Err(TankError::CellFull(cell));
        }
        if ml > 0 {
            c.fluid = Some(fluid);
            c.reserved += ml;
        }
        Ok(())
    }

    /// Cancels reserved space without withdrawing any stored fluid.
    pub fn release(&mut self, cell: usize, ml: u64) -> Result<(), TankError> {
        let c = self.cells.get_mut(cell).ok_or(TankError::Short)?;
        c.reserved = c.reserved.checked_sub(ml).ok_or(TankError::Short)?;
        c.clear_empty();
        Ok(())
    }

    /// Turns `ml` of a cell's reservation into held fluid.
    pub fn fill(&mut self, cell: usize, ml: u64) -> Result<(), TankError> {
        let c = self.cells.get_mut(cell).ok_or(TankError::Short)?;
        if ml > c.reserved {
            return Err(TankError::Short);
        }
        c.reserved -= ml;
        c.held += ml;
        Ok(())
    }

    /// Takes `ml` out of a cell; an empty cell without a designation becomes unbound.
    pub fn drain(&mut self, cell: usize, ml: u64) -> Result<(), TankError> {
        let c = self.cells.get_mut(cell).ok_or(TankError::Short)?;
        c.held = c.held.checked_sub(ml).ok_or(TankError::Short)?;
        c.clear_empty();
        Ok(())
    }

    /// Validates a cell designation without changing its balance.
    pub fn check_designation(&self, cell: usize, fluid: Option<&F>) -> Result<(), TankError> {
        let c = self.cells.get(cell).ok_or(TankError::UnknownCell(cell))?;
        if fluid.is_some() && c.held + c.reserved > 0 && fluid != c.fluid.as_ref() {
            return Err(TankError::WrongFluid(cell));
        }
        Ok(())
    }

    /// Pins a fluid to a cell, or restores automatic binding without moving any liquid.
    pub fn designate(&mut self, cell: usize, fluid: Option<F>) -> Result<(), TankError> {
        self.check_designation(cell, fluid.as_ref())?;
        let c = &mut self.cells[cell];
        c.designated = fluid.is_some();
        if let Some(fluid) = fluid {
            c.fluid = Some(fluid);
        }
        c.clear_empty();
        Ok(())
    }

    /// Explicitly designated fluid, if any.
    pub fn designation(&self, cell: usize) -> Option<&F> {
        self.cells
            .get(cell)
            .filter(|c| c.designated)?
            .fluid
            .as_ref()
    }

    /// Fluid bound to a cell, if any.
    pub fn kind(&self, cell: usize) -> Option<&F> {
        self.cells.get(cell)?.fluid.as_ref()
    }

    /// (held, reserved) of a cell.
    pub fn volumes(&self, cell: usize) -> Option<(u64, u64)> {
        self.cells.get(cell).map(|c| (c.held, c.reserved))
    }
}

impl<F> Cell<F> {
    fn clear_empty(&mut self) {
        if !self.designated && self.held == 0 && self.reserved == 0 {
            self.fluid = None;
        }
    }
}
