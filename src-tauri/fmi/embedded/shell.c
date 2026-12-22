/* fabelica's FMI 3.0 Co-Simulation shell of an exported controller, the part every embedded FMU
   shares (the part above it is the model's own: its cycle, its variables by value reference). One
   instance, in static memory: no heap. One fmi3DoStep is one cycle of the exported code, its
   communication step the cycle (fixedInternalStepSize, within a billionth); the outputs after it are that
   cycle's, which read the inputs set before it. A parameter set is taken on (recalibrated) before
   the next cycle. A cycle that faults (a value out of its declared range, not a number) is an
   fmi3Error. Logging goes through the importer's logMessage alone. */

enum { RMC_FREE, RMC_INSTANTIATED, RMC_INITIALIZATION, RMC_STEP, RMC_TERMINATED };

static struct {
    int mode;
    bool logging;
    fmi3InstanceEnvironment environment;
    fmi3LogMessageCallback log;
} rmc;

static void rmc_say(fmi3Status status, const char *message) {
    if (rmc.log != NULL && (rmc.logging || status >= fmi3Error)) {
        rmc.log(rmc.environment, status, status >= fmi3Error ? "logStatusError" : "logEvents", message);
    }
}

static bool rmc_ours(fmi3Instance instance) {
    return instance == (fmi3Instance)&rmc && rmc.mode != RMC_FREE;
}

static fmi3Status rmc_refuse(fmi3Instance instance, const char *message) {
    if (rmc_ours(instance)) rmc_say(fmi3Error, message);
    return fmi3Error;
}

static bool rmc_faulted(void) {
    return (rmc_state.rumoca_galec_error_signal_status & RUMOCA_GALEC_FAULT) != 0u;
}

/* From zeroed memory: its startup sets every value, its parameters' defaults among them. */
static void rmc_start(void) {
    memset(&rmc_state, 0, sizeof rmc_state);
    RMC_STARTUP(&rmc_state);
    rmc_dirty = false;
    rmc_time = 0.0;
}

static fmi3Status rmc_recalibrate(void) {
    if (!rmc_dirty) return fmi3OK;
    RMC_RECALIBRATE(&rmc_state);
    /* (faulted: still to be done, so that a call again refuses again, not steps with the value refused) */
    if (rmc_faulted()) {
        rmc_say(fmi3Error, "a parameter set is out of its range: the recalibration faulted");
        return fmi3Error;
    }
    rmc_dirty = false;
    return fmi3OK;
}

const char *fmi3GetVersion(void) {
    return fmi3Version;
}

fmi3Status fmi3SetDebugLogging(fmi3Instance instance, fmi3Boolean loggingOn, size_t nCategories, const fmi3String categories[]) {
    (void)nCategories; (void)categories;
    if (!rmc_ours(instance)) return fmi3Error;
    rmc.logging = loggingOn;
    return fmi3OK;
}

fmi3Instance fmi3InstantiateCoSimulation(fmi3String instanceName, fmi3String instantiationToken, fmi3String resourcePath, fmi3Boolean visible, fmi3Boolean loggingOn, fmi3Boolean eventModeUsed, fmi3Boolean earlyReturnAllowed, const fmi3ValueReference requiredIntermediateVariables[], size_t nRequiredIntermediateVariables, fmi3InstanceEnvironment instanceEnvironment, fmi3LogMessageCallback logMessage, fmi3IntermediateUpdateCallback intermediateUpdate) {
    (void)instanceName; (void)resourcePath; (void)visible; (void)earlyReturnAllowed; (void)requiredIntermediateVariables; (void)nRequiredIntermediateVariables; (void)intermediateUpdate;
    const char *refused = NULL;
    if (rmc.mode != RMC_FREE) {
        refused = "one instance per process (canBeInstantiatedOnlyOncePerProcess): free the one there is first";
    } else if (instantiationToken == NULL || strcmp(instantiationToken, RMC_TOKEN) != 0) {
        refused = "the instantiation token is not this FMU's";
    } else if (eventModeUsed) {
        refused = "this FMU has no event mode (hasEventMode=\"false\")";
    }
    if (refused != NULL) {
        if (logMessage != NULL) logMessage(instanceEnvironment, fmi3Error, "logStatusError", refused);
        return NULL;
    }
    rmc.environment = instanceEnvironment;
    rmc.log = logMessage;
    rmc.logging = loggingOn;
    rmc_start();
    if (rmc_faulted()) {
        if (logMessage != NULL) logMessage(instanceEnvironment, fmi3Error, "logStatusError", "its startup faulted");
        return NULL;
    }
    rmc.mode = RMC_INSTANTIATED;
    return (fmi3Instance)&rmc;
}

void fmi3FreeInstance(fmi3Instance instance) {
    if (rmc_ours(instance)) rmc.mode = RMC_FREE;
}

fmi3Status fmi3EnterInitializationMode(fmi3Instance instance, fmi3Boolean toleranceDefined, fmi3Float64 tolerance, fmi3Float64 startTime, fmi3Boolean stopTimeDefined, fmi3Float64 stopTime) {
    (void)toleranceDefined; (void)tolerance; (void)stopTimeDefined; (void)stopTime;
    if (!rmc_ours(instance) || rmc.mode != RMC_INSTANTIATED) return rmc_refuse(instance, "fmi3EnterInitializationMode: not as instantiated");
    rmc_time = startTime;
    rmc.mode = RMC_INITIALIZATION;
    return fmi3OK;
}

fmi3Status fmi3ExitInitializationMode(fmi3Instance instance) {
    if (!rmc_ours(instance) || rmc.mode != RMC_INITIALIZATION) return rmc_refuse(instance, "fmi3ExitInitializationMode: not in Initialization Mode");
    if (rmc_recalibrate() != fmi3OK) return fmi3Error;
    rmc.mode = RMC_STEP;
    return fmi3OK;
}

fmi3Status fmi3DoStep(fmi3Instance instance, fmi3Float64 currentCommunicationPoint, fmi3Float64 communicationStepSize, fmi3Boolean noSetFMUStatePriorToCurrentPoint, fmi3Boolean *eventHandlingNeeded, fmi3Boolean *terminateSimulation, fmi3Boolean *earlyReturn, fmi3Float64 *lastSuccessfulTime) {
    (void)noSetFMUStatePriorToCurrentPoint;
    if (eventHandlingNeeded != NULL) *eventHandlingNeeded = fmi3False;
    if (terminateSimulation != NULL) *terminateSimulation = fmi3False;
    if (earlyReturn != NULL) *earlyReturn = fmi3False;
    if (!rmc_ours(instance) || rmc.mode != RMC_STEP) return rmc_refuse(instance, "fmi3DoStep: not in Step Mode");
    /* (the cycle within a billionth of it and the rounding of the time: an importer that steps by the
       difference of two times, 0.048 - 0.032, gets the cycle a rounding off, late in a run one of the
       time's size, 4096.001 - 4096; 4 of the time's ulps, written without <math.h>) */
    const fmi3Float64 at = currentCommunicationPoint < 0.0 ? -currentCommunicationPoint : currentCommunicationPoint;
    const fmi3Float64 slack = 1e-9 * RMC_TS + 8.881784197001252e-16 * at;
    if (communicationStepSize - RMC_TS > slack || RMC_TS - communicationStepSize > slack) return rmc_refuse(instance, "fmi3DoStep: its step is not this FMU's cycle (fixedInternalStepSize): one DoStep is one cycle");
    if (rmc_recalibrate() != fmi3OK) return fmi3Error;
    RMC_DOSTEP(&rmc_state);
    if (rmc_faulted()) {
        rmc_say(fmi3Error, "the cycle faulted: a value out of its declared range or not a number");
        return fmi3Error;
    }
    rmc_time = currentCommunicationPoint + communicationStepSize;
    if (lastSuccessfulTime != NULL) *lastSuccessfulTime = rmc_time;
    return fmi3OK;
}

fmi3Status fmi3Terminate(fmi3Instance instance) {
    if (!rmc_ours(instance) || (rmc.mode != RMC_STEP && rmc.mode != RMC_INITIALIZATION)) return rmc_refuse(instance, "fmi3Terminate: not running");
    rmc.mode = RMC_TERMINATED;
    return fmi3OK;
}

fmi3Status fmi3Reset(fmi3Instance instance) {
    if (!rmc_ours(instance)) return fmi3Error;
    rmc_start();
    if (rmc_faulted()) return rmc_refuse(instance, "fmi3Reset: its startup faulted");
    rmc.mode = RMC_INSTANTIATED;
    return fmi3OK;
}

/* Get and set by value reference, one value each (no arrays); the loops bounded by the number of
   variables (a longer list is refused). An input or a tunable parameter is set as instantiated,
   in Initialization Mode and between steps; an output or a calculated parameter is read only. */
#define RMC_GET_SET(T) \
fmi3Status fmi3Get##T(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3##T values[], size_t nValues) { \
    if (!rmc_ours(instance)) return fmi3Error; \
    if (nValueReferences != nValues || nValueReferences > RMC_VARIABLES) return rmc_refuse(instance, "fmi3Get" #T ": one value per value reference, at most as many as it has variables"); \
    /* (a tunable parameter set since: the calculated ones it gives read as it gives them now) */ \
    if (rmc_recalibrate() != fmi3OK) return fmi3Error; \
    for (size_t i = 0; i < nValueReferences; ++i) { \
        if (rmc_get_##T(valueReferences[i], &values[i]) != 0) return rmc_refuse(instance, "fmi3Get" #T ": no such " #T " variable"); \
    } \
    return fmi3OK; \
} \
fmi3Status fmi3Set##T(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3##T values[], size_t nValues) { \
    if (!rmc_ours(instance)) return fmi3Error; \
    if (rmc.mode == RMC_TERMINATED) return rmc_refuse(instance, "fmi3Set" #T ": terminated"); \
    if (nValueReferences != nValues || nValueReferences > RMC_VARIABLES) return rmc_refuse(instance, "fmi3Set" #T ": one value per value reference, at most as many as it has variables"); \
    for (size_t i = 0; i < nValueReferences; ++i) { \
        if (rmc_set_##T(valueReferences[i], values[i]) != 0) return rmc_refuse(instance, "fmi3Set" #T ": no such " #T " input or tunable parameter"); \
    } \
    return fmi3OK; \
}
RMC_GET_SET(Float32)
RMC_GET_SET(Float64)
RMC_GET_SET(Int8)
RMC_GET_SET(UInt8)
RMC_GET_SET(Int16)
RMC_GET_SET(UInt16)
RMC_GET_SET(Int32)
RMC_GET_SET(UInt32)
RMC_GET_SET(Int64)
RMC_GET_SET(UInt64)
RMC_GET_SET(Boolean)

/* What this FMU does not do: model exchange, scheduled execution, events, clocks, strings,
   binaries, its state, derivatives. */
fmi3Instance fmi3InstantiateModelExchange(fmi3String instanceName, fmi3String instantiationToken, fmi3String resourcePath, fmi3Boolean visible, fmi3Boolean loggingOn, fmi3InstanceEnvironment instanceEnvironment, fmi3LogMessageCallback logMessage) { (void)instanceName; (void)instantiationToken; (void)resourcePath; (void)visible; (void)loggingOn; (void)instanceEnvironment; (void)logMessage; if (logMessage != NULL) logMessage(instanceEnvironment, fmi3Error, "logStatusError", "fmi3InstantiateModelExchange: this FMU is for co-simulation alone"); return NULL; }
fmi3Instance fmi3InstantiateScheduledExecution(fmi3String instanceName, fmi3String instantiationToken, fmi3String resourcePath, fmi3Boolean visible, fmi3Boolean loggingOn, fmi3InstanceEnvironment instanceEnvironment, fmi3LogMessageCallback logMessage, fmi3ClockUpdateCallback clockUpdate, fmi3LockPreemptionCallback lockPreemption, fmi3UnlockPreemptionCallback unlockPreemption) { (void)instanceName; (void)instantiationToken; (void)resourcePath; (void)visible; (void)loggingOn; (void)instanceEnvironment; (void)logMessage; (void)clockUpdate; (void)lockPreemption; (void)unlockPreemption; if (logMessage != NULL) logMessage(instanceEnvironment, fmi3Error, "logStatusError", "fmi3InstantiateScheduledExecution: this FMU is for co-simulation alone"); return NULL; }
fmi3Status fmi3EnterEventMode(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3EnterEventMode: not supported by this FMU"); }
fmi3Status fmi3GetString(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3String values[], size_t nValues) { (void)valueReferences; (void)nValueReferences; (void)values; (void)nValues; return rmc_refuse(instance, "fmi3GetString: not supported by this FMU"); }
fmi3Status fmi3GetBinary(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, size_t valueSizes[], fmi3Binary values[], size_t nValues) { (void)valueReferences; (void)nValueReferences; (void)valueSizes; (void)values; (void)nValues; return rmc_refuse(instance, "fmi3GetBinary: not supported by this FMU"); }
fmi3Status fmi3GetClock(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3Clock values[]) { (void)valueReferences; (void)nValueReferences; (void)values; return rmc_refuse(instance, "fmi3GetClock: not supported by this FMU"); }
fmi3Status fmi3SetString(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3String values[], size_t nValues) { (void)valueReferences; (void)nValueReferences; (void)values; (void)nValues; return rmc_refuse(instance, "fmi3SetString: not supported by this FMU"); }
fmi3Status fmi3SetBinary(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const size_t valueSizes[], const fmi3Binary values[], size_t nValues) { (void)valueReferences; (void)nValueReferences; (void)valueSizes; (void)values; (void)nValues; return rmc_refuse(instance, "fmi3SetBinary: not supported by this FMU"); }
fmi3Status fmi3SetClock(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3Clock values[]) { (void)valueReferences; (void)nValueReferences; (void)values; return rmc_refuse(instance, "fmi3SetClock: not supported by this FMU"); }
fmi3Status fmi3GetNumberOfVariableDependencies(fmi3Instance instance, fmi3ValueReference valueReference, size_t* nDependencies) { (void)valueReference; (void)nDependencies; return rmc_refuse(instance, "fmi3GetNumberOfVariableDependencies: not supported by this FMU"); }
fmi3Status fmi3GetVariableDependencies(fmi3Instance instance, fmi3ValueReference dependent, size_t elementIndicesOfDependent[], fmi3ValueReference independents[], size_t elementIndicesOfIndependents[], fmi3DependencyKind dependencyKinds[], size_t nDependencies) { (void)dependent; (void)elementIndicesOfDependent; (void)independents; (void)elementIndicesOfIndependents; (void)dependencyKinds; (void)nDependencies; return rmc_refuse(instance, "fmi3GetVariableDependencies: not supported by this FMU"); }
fmi3Status fmi3GetFMUState(fmi3Instance instance, fmi3FMUState* FMUState) { (void)FMUState; return rmc_refuse(instance, "fmi3GetFMUState: not supported by this FMU"); }
fmi3Status fmi3SetFMUState(fmi3Instance instance, fmi3FMUState FMUState) { (void)FMUState; return rmc_refuse(instance, "fmi3SetFMUState: not supported by this FMU"); }
fmi3Status fmi3FreeFMUState(fmi3Instance instance, fmi3FMUState* FMUState) { (void)FMUState; return rmc_refuse(instance, "fmi3FreeFMUState: not supported by this FMU"); }
fmi3Status fmi3SerializedFMUStateSize(fmi3Instance instance, fmi3FMUState FMUState, size_t* size) { (void)FMUState; (void)size; return rmc_refuse(instance, "fmi3SerializedFMUStateSize: not supported by this FMU"); }
fmi3Status fmi3SerializeFMUState(fmi3Instance instance, fmi3FMUState FMUState, fmi3Byte serializedState[], size_t size) { (void)FMUState; (void)serializedState; (void)size; return rmc_refuse(instance, "fmi3SerializeFMUState: not supported by this FMU"); }
fmi3Status fmi3DeserializeFMUState(fmi3Instance instance, const fmi3Byte serializedState[], size_t size, fmi3FMUState* FMUState) { (void)serializedState; (void)size; (void)FMUState; return rmc_refuse(instance, "fmi3DeserializeFMUState: not supported by this FMU"); }
fmi3Status fmi3GetDirectionalDerivative(fmi3Instance instance, const fmi3ValueReference unknowns[], size_t nUnknowns, const fmi3ValueReference knowns[], size_t nKnowns, const fmi3Float64 seed[], size_t nSeed, fmi3Float64 sensitivity[], size_t nSensitivity) { (void)unknowns; (void)nUnknowns; (void)knowns; (void)nKnowns; (void)seed; (void)nSeed; (void)sensitivity; (void)nSensitivity; return rmc_refuse(instance, "fmi3GetDirectionalDerivative: not supported by this FMU"); }
fmi3Status fmi3GetAdjointDerivative(fmi3Instance instance, const fmi3ValueReference unknowns[], size_t nUnknowns, const fmi3ValueReference knowns[], size_t nKnowns, const fmi3Float64 seed[], size_t nSeed, fmi3Float64 sensitivity[], size_t nSensitivity) { (void)unknowns; (void)nUnknowns; (void)knowns; (void)nKnowns; (void)seed; (void)nSeed; (void)sensitivity; (void)nSensitivity; return rmc_refuse(instance, "fmi3GetAdjointDerivative: not supported by this FMU"); }
fmi3Status fmi3EnterConfigurationMode(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3EnterConfigurationMode: not supported by this FMU"); }
fmi3Status fmi3ExitConfigurationMode(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3ExitConfigurationMode: not supported by this FMU"); }
fmi3Status fmi3GetIntervalDecimal(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3Float64 intervals[], fmi3IntervalQualifier qualifiers[]) { (void)valueReferences; (void)nValueReferences; (void)intervals; (void)qualifiers; return rmc_refuse(instance, "fmi3GetIntervalDecimal: not supported by this FMU"); }
fmi3Status fmi3GetIntervalFraction(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3UInt64 counters[], fmi3UInt64 resolutions[], fmi3IntervalQualifier qualifiers[]) { (void)valueReferences; (void)nValueReferences; (void)counters; (void)resolutions; (void)qualifiers; return rmc_refuse(instance, "fmi3GetIntervalFraction: not supported by this FMU"); }
fmi3Status fmi3GetShiftDecimal(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3Float64 shifts[]) { (void)valueReferences; (void)nValueReferences; (void)shifts; return rmc_refuse(instance, "fmi3GetShiftDecimal: not supported by this FMU"); }
fmi3Status fmi3GetShiftFraction(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, fmi3UInt64 counters[], fmi3UInt64 resolutions[]) { (void)valueReferences; (void)nValueReferences; (void)counters; (void)resolutions; return rmc_refuse(instance, "fmi3GetShiftFraction: not supported by this FMU"); }
fmi3Status fmi3SetIntervalDecimal(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3Float64 intervals[]) { (void)valueReferences; (void)nValueReferences; (void)intervals; return rmc_refuse(instance, "fmi3SetIntervalDecimal: not supported by this FMU"); }
fmi3Status fmi3SetIntervalFraction(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3UInt64 counters[], const fmi3UInt64 resolutions[]) { (void)valueReferences; (void)nValueReferences; (void)counters; (void)resolutions; return rmc_refuse(instance, "fmi3SetIntervalFraction: not supported by this FMU"); }
fmi3Status fmi3SetShiftDecimal(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3Float64 shifts[]) { (void)valueReferences; (void)nValueReferences; (void)shifts; return rmc_refuse(instance, "fmi3SetShiftDecimal: not supported by this FMU"); }
fmi3Status fmi3SetShiftFraction(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3UInt64 counters[], const fmi3UInt64 resolutions[]) { (void)valueReferences; (void)nValueReferences; (void)counters; (void)resolutions; return rmc_refuse(instance, "fmi3SetShiftFraction: not supported by this FMU"); }
fmi3Status fmi3EvaluateDiscreteStates(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3EvaluateDiscreteStates: not supported by this FMU"); }
fmi3Status fmi3UpdateDiscreteStates(fmi3Instance instance, fmi3Boolean* discreteStatesNeedUpdate, fmi3Boolean* terminateSimulation, fmi3Boolean* nominalsOfContinuousStatesChanged, fmi3Boolean* valuesOfContinuousStatesChanged, fmi3Boolean* nextEventTimeDefined, fmi3Float64* nextEventTime) { (void)discreteStatesNeedUpdate; (void)terminateSimulation; (void)nominalsOfContinuousStatesChanged; (void)valuesOfContinuousStatesChanged; (void)nextEventTimeDefined; (void)nextEventTime; return rmc_refuse(instance, "fmi3UpdateDiscreteStates: not supported by this FMU"); }
fmi3Status fmi3EnterContinuousTimeMode(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3EnterContinuousTimeMode: not supported by this FMU"); }
fmi3Status fmi3CompletedIntegratorStep(fmi3Instance instance, fmi3Boolean noSetFMUStatePriorToCurrentPoint, fmi3Boolean* enterEventMode, fmi3Boolean* terminateSimulation) { (void)noSetFMUStatePriorToCurrentPoint; (void)enterEventMode; (void)terminateSimulation; return rmc_refuse(instance, "fmi3CompletedIntegratorStep: not supported by this FMU"); }
fmi3Status fmi3SetTime(fmi3Instance instance, fmi3Float64 time) { (void)time; return rmc_refuse(instance, "fmi3SetTime: not supported by this FMU"); }
fmi3Status fmi3SetContinuousStates(fmi3Instance instance, const fmi3Float64 continuousStates[], size_t nContinuousStates) { (void)continuousStates; (void)nContinuousStates; return rmc_refuse(instance, "fmi3SetContinuousStates: not supported by this FMU"); }
fmi3Status fmi3GetContinuousStateDerivatives(fmi3Instance instance, fmi3Float64 derivatives[], size_t nContinuousStates) { (void)derivatives; (void)nContinuousStates; return rmc_refuse(instance, "fmi3GetContinuousStateDerivatives: not supported by this FMU"); }
fmi3Status fmi3GetEventIndicators(fmi3Instance instance, fmi3Float64 eventIndicators[], size_t nEventIndicators) { (void)eventIndicators; (void)nEventIndicators; return rmc_refuse(instance, "fmi3GetEventIndicators: not supported by this FMU"); }
fmi3Status fmi3GetContinuousStates(fmi3Instance instance, fmi3Float64 continuousStates[], size_t nContinuousStates) { (void)continuousStates; (void)nContinuousStates; return rmc_refuse(instance, "fmi3GetContinuousStates: not supported by this FMU"); }
fmi3Status fmi3GetNominalsOfContinuousStates(fmi3Instance instance, fmi3Float64 nominals[], size_t nContinuousStates) { (void)nominals; (void)nContinuousStates; return rmc_refuse(instance, "fmi3GetNominalsOfContinuousStates: not supported by this FMU"); }
fmi3Status fmi3GetNumberOfEventIndicators(fmi3Instance instance, size_t* nEventIndicators) { (void)nEventIndicators; return rmc_refuse(instance, "fmi3GetNumberOfEventIndicators: not supported by this FMU"); }
fmi3Status fmi3GetNumberOfContinuousStates(fmi3Instance instance, size_t* nContinuousStates) { (void)nContinuousStates; return rmc_refuse(instance, "fmi3GetNumberOfContinuousStates: not supported by this FMU"); }
fmi3Status fmi3EnterStepMode(fmi3Instance instance) {  return rmc_refuse(instance, "fmi3EnterStepMode: not supported by this FMU"); }
fmi3Status fmi3GetOutputDerivatives(fmi3Instance instance, const fmi3ValueReference valueReferences[], size_t nValueReferences, const fmi3Int32 orders[], fmi3Float64 values[], size_t nValues) { (void)valueReferences; (void)nValueReferences; (void)orders; (void)values; (void)nValues; return rmc_refuse(instance, "fmi3GetOutputDerivatives: not supported by this FMU"); }
fmi3Status fmi3ActivateModelPartition(fmi3Instance instance, fmi3ValueReference clockReference, fmi3Float64 activationTime) { (void)clockReference; (void)activationTime; return rmc_refuse(instance, "fmi3ActivateModelPartition: not supported by this FMU"); }
